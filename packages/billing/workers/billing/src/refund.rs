//! Refunds (`order.refunded`): a refunded payment takes its credits back. A
//! top-up loses the matching share of its prepaid credits, and a plan change
//! (an upgrade's prorated charge) the matching share of the extra credits it
//! granted; never below a zero balance, so credits already spent stay spent. A
//! fully refunded plan payment ends the plan now. Partial refunds of a plan
//! payment are logged for review and change nothing.

use crate::store::{self, OrderRow};
use crate::{changes, fulfil, odoo, push};
use fnchain_billing_core::polar::RefundedOrder;
use fnchain_billing_core::quote::Billing;
use fnchain_billing_core::refund::{claw_credits, covers_current_period, paid_basis};
use fnchain_shared_core::ApiResult;
use fnchain_shared_edge as edge;
use serde_json::{Value, json};
use worker::Env;

fn ignored(why: &str) -> ApiResult<Value> {
    Ok(json!({ "ignored": why }))
}

pub async fn order_refunded(env: &Env, r: RefundedOrder) -> ApiResult<Value> {
    let db = push::db(env)?;
    let Some(order) = find_order(&db, &r.provider_order, r.order_id.as_deref()).await? else {
        return ignored("order is not ours");
    };
    apply(env, order, r).await
}

/// Apply a refund of `r.refunded_cents` (the total so far) to one of our orders.
pub async fn apply(env: &Env, order: OrderRow, r: RefundedOrder) -> ApiResult<Value> {
    if order.status != "paid" {
        return ignored("order was not paid");
    }
    if r.account_id
        .as_deref()
        .is_some_and(|a| a != order.account_id)
    {
        edge::log(
            "billing",
            "refund_mismatch",
            json!({ "order_id": order.id, "provider_order": r.provider_order }),
        );
        return ignored("account does not match the order");
    }
    let paid = paid_basis(order.total_usd_cents, r.net_cents);
    if order.kind == "topup" {
        return claw(env, &order, r.refunded_cents, paid, "prepaid").await;
    }
    if order.source == "plan_change" {
        // The extra credits of an upgrade's prorated charge. The plan stays:
        // Polar keeps the subscription on the new product.
        return claw(env, &order, r.refunded_cents, paid, "monthly").await;
    }
    subscription(env, &order, &r, paid).await
}

/// The order a Polar order paid: from the id map, our id for orders billing
/// made itself (renewals, plan changes), then the checkout metadata. Metadata
/// comes last: a renewal or plan change order carries the subscription's
/// metadata, which names its first order.
pub async fn find_order(
    db: &worker::D1Database,
    provider_order: &str,
    metadata_order: Option<&str>,
) -> ApiResult<Option<OrderRow>> {
    if let Some(id) = changes::order_for_provider(db, provider_order).await?
        && let Some(o) = store::order(db, &id).await?
    {
        return Ok(Some(o));
    }
    if let Some(o) = store::order(db, &format!("ord_{}", fulfil::hex_id(provider_order))).await? {
        return Ok(Some(o));
    }
    match metadata_order {
        Some(id) => store::order(db, id).await,
        None => Ok(None),
    }
}

/// Take back the share of an order's credits that `refunded` cents of `paid`
/// stand for, less what earlier refunds and disputes of the order took.
pub async fn claw(
    env: &Env,
    order: &OrderRow,
    refunded: i64,
    paid: i64,
    bucket: &str,
) -> ApiResult<Value> {
    let db = push::db(env)?;
    let target = claw_credits(order.credits.unwrap_or(0), paid, refunded);
    let done = store::refunded_credits(&db, &order.account_id, &order.id).await?;
    let delta = target - done;
    if delta <= 0 {
        return Ok(json!({ "order_id": order.id, "clawed_back": 0 }));
    }
    push::grant(
        env,
        &order.account_id,
        -delta,
        bucket,
        "refund",
        &format!("refund:{}:{}", order.id, refunded),
        None,
        None,
    )
    .await?;
    Ok(json!({ "order_id": order.id, "clawed_back": delta }))
}

async fn subscription(
    env: &Env,
    order: &OrderRow,
    r: &RefundedOrder,
    paid: i64,
) -> ApiResult<Value> {
    let db = push::db(env)?;
    let full = paid > 0 && r.refunded_cents >= paid;
    let Some(mut s) = store::subscription(&db, &order.account_id).await? else {
        return ignored("no subscription");
    };
    let same_sub = match (&r.subscription, &s.provider_ref) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    };
    let now = edge::now_ms();
    let current = Billing::parse(&s.billing)
        .is_some_and(|b| covers_current_period(order.paid_at.unwrap_or(0), s.paid_until, b));
    if !(full && same_sub && current && s.status != "canceled") {
        edge::log(
            "billing",
            "refund_review",
            json!({ "order_id": order.id, "refunded_cents": r.refunded_cents, "paid_cents": paid,
                "full": full, "current_period": current }),
        );
        return ignored("refund needs review");
    }
    s.status = "canceled".into();
    s.period_end = s.period_end.min(now);
    s.updated_at = now;
    store::save_subscription(&db, &s).await?;
    push::push_settings(env, &s.account_id).await?;
    fulfil::run_period(env, &s, now).await?;
    odoo::subscription_canceled(env, &s.account_id).await;
    Ok(json!({ "account_id": s.account_id, "revoked": true }))
}
