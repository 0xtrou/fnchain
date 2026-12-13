//! Disputes (`dispute.created`, `dispute.updated`): a chargeback freezes the
//! credits the disputed order paid for until the bank decides.
//!
//! - Open: the order's credits (its disputed share) are taken from the bucket
//!   they went to, never below zero, so the balance stays usable and credits
//!   already spent stay spent. The amount actually taken is kept.
//! - Won: the frozen credits come back.
//! - Lost: they stay taken, and the order counts as refunded in full: a plan
//!   payment of the current period ends the plan, as a full refund does.
//! - Prevented: Polar refunded before the dispute escalated. The freeze is
//!   released and the `order.refunded` event takes back the refunded share.
//!
//! Freezes are ledger rows with refs `refund:{order}:dispute:{id}`, so a later
//! refund of the same order counts them and never takes credits twice.

use crate::changes::{self, DisputeRow};
use crate::push;
use crate::refund;
use crate::store::{self, OrderRow};
use fnchain_billing_core::polar::{Dispute, DisputeState, RefundedOrder};
use fnchain_billing_core::refund::{claw_credits, paid_basis};
use fnchain_shared_core::ApiResult;
use fnchain_shared_edge as edge;
use serde_json::{Value, json};
use worker::Env;

/// The bucket an order's credits went to.
fn bucket(order: &OrderRow) -> &'static str {
    if order.kind == "topup" {
        "prepaid"
    } else {
        "monthly"
    }
}

pub async fn dispute(env: &Env, d: Dispute) -> ApiResult<Value> {
    let db = push::db(env)?;
    let Some(order) = refund::find_order(&db, &d.provider_order, None).await? else {
        return Ok(json!({ "ignored": "order is not ours" }));
    };
    if d.account_id
        .as_deref()
        .is_some_and(|a| a != order.account_id)
    {
        edge::log(
            "billing",
            "dispute_mismatch",
            json!({ "order_id": order.id, "dispute_id": d.id }),
        );
        return Ok(json!({ "ignored": "account does not match the order" }));
    }
    let now = edge::now_ms();
    let row = match changes::dispute(&db, &d.id).await? {
        Some(r) if r.order_id != order.id => {
            return Ok(json!({ "ignored": "dispute belongs to another order" }));
        }
        Some(r) => r,
        None => freeze(env, &order, &d, now).await?,
    };
    edge::log(
        "billing",
        "dispute",
        json!({ "order_id": order.id, "dispute_id": d.id, "state": format!("{:?}", d.state),
            "frozen": row.frozen, "account_id": order.account_id }),
    );
    match d.state {
        DisputeState::Open => {
            Ok(json!({ "dispute": d.id, "status": "open", "frozen": row.frozen }))
        }
        DisputeState::Won => release(env, &row, "won", now).await,
        DisputeState::Prevented => release(env, &row, "prevented", now).await,
        DisputeState::Lost => lost(env, &order, &row, now).await,
    }
}

/// Take the disputed share of the order's credits and remember what was taken.
async fn freeze(env: &Env, order: &OrderRow, d: &Dispute, now: i64) -> ApiResult<DisputeRow> {
    let db = push::db(env)?;
    let paid = paid_basis(order.total_usd_cents, None);
    // A dispute without an amount covers the whole order.
    let disputed = if d.amount_cents > 0 {
        d.amount_cents
    } else {
        paid
    };
    let share = claw_credits(order.credits.unwrap_or(0), paid, disputed);
    let done = store::refunded_credits(&db, &order.account_id, &order.id).await?;
    let want = (share - done).max(0);
    let mut taken = 0;
    if want > 0 {
        let r = push::grant(
            env,
            &order.account_id,
            -want,
            bucket(order),
            "refund",
            &format!("refund:{}:dispute:{}", order.id, d.id),
            None,
            None,
        )
        .await?;
        taken = -r.get("applied").and_then(Value::as_i64).unwrap_or(0);
    }
    let row = DisputeRow {
        id: d.id.clone(),
        account_id: order.account_id.clone(),
        order_id: order.id.clone(),
        status: "open".into(),
        bucket: bucket(order).into(),
        frozen: taken.max(0),
    };
    changes::insert_dispute(&db, &row, now).await?;
    Ok(changes::dispute(&db, &d.id).await?.unwrap_or(row))
}

/// Give the frozen credits back (won, or prevented by a refund).
async fn release(env: &Env, row: &DisputeRow, to: &str, now: i64) -> ApiResult<Value> {
    let db = push::db(env)?;
    if !changes::close_dispute(&db, &row.id, to, now).await? {
        return Ok(json!({ "dispute": row.id, "status": row.status, "released": 0 }));
    }
    if row.frozen > 0 {
        push::grant(
            env,
            &row.account_id,
            row.frozen,
            &row.bucket,
            "refund",
            &format!("refund:{}:dispute:{}:{to}", row.order_id, row.id),
            None,
            None,
        )
        .await?;
    }
    Ok(json!({ "dispute": row.id, "status": to, "released": row.frozen }))
}

/// A lost dispute is a full refund: the credits stay taken, and a plan
/// payment for the current period ends the plan.
async fn lost(env: &Env, order: &OrderRow, row: &DisputeRow, now: i64) -> ApiResult<Value> {
    let db = push::db(env)?;
    if !changes::close_dispute(&db, &row.id, "lost", now).await? {
        return Ok(json!({ "dispute": row.id, "status": row.status }));
    }
    let r = RefundedOrder {
        provider_order: order.provider_ref.clone().unwrap_or_default(),
        order_id: Some(order.id.clone()),
        account_id: Some(order.account_id.clone()),
        refunded_cents: order.total_usd_cents,
        net_cents: None,
        subscription: None,
    };
    let out = refund::apply(env, order.clone(), r).await?;
    Ok(json!({ "dispute": row.id, "status": "lost", "frozen": row.frozen, "refund": out }))
}
