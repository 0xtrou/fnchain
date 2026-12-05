//! Refunds (`order.refunded`): a refunded payment takes its credits back. A
//! top-up loses the matching share of its prepaid credits (never below a zero
//! balance, so credits already spent stay spent); a fully refunded plan
//! payment ends the plan now. Partial refunds of a plan payment are logged for
//! review and change nothing.

use crate::store::{self, OrderRow};
use crate::{fulfil, odoo, push};
use serde_json::{Value, json};
use snapfzz_billing_core::polar::RefundedOrder;
use snapfzz_billing_core::quote::Billing;
use snapfzz_billing_core::refund::{claw_credits, covers_current_period, paid_basis};
use snapfzz_shared_core::ApiResult;
use snapfzz_shared_edge as edge;
use worker::Env;

fn ignored(why: &str) -> ApiResult<Value> {
    Ok(json!({ "ignored": why }))
}

pub async fn order_refunded(env: &Env, r: RefundedOrder) -> ApiResult<Value> {
    let db = push::db(env)?;
    let id = r
        .order_id
        .clone()
        .unwrap_or_else(|| format!("ord_{}", fulfil::hex_id(&r.provider_order)));
    let Some(order) = store::order(&db, &id).await? else {
        return ignored("order is not ours");
    };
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
        return topup(env, &order, &r, paid).await;
    }
    subscription(env, &order, &r, paid).await
}

async fn topup(env: &Env, order: &OrderRow, r: &RefundedOrder, paid: i64) -> ApiResult<Value> {
    let db = push::db(env)?;
    let target = claw_credits(order.credits.unwrap_or(0), paid, r.refunded_cents);
    let done = store::refunded_credits(&db, &order.account_id, &order.id).await?;
    let delta = target - done;
    if delta <= 0 {
        return Ok(json!({ "order_id": order.id, "clawed_back": 0 }));
    }
    push::grant(
        env,
        &order.account_id,
        -delta,
        "prepaid",
        "refund",
        &format!("refund:{}:{}", order.id, r.refunded_cents),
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
