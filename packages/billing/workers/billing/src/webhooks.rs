//! Payment webhooks. One handler for Polar and for the dev provider.

use crate::store::{self, SubRow};
use crate::{fulfil, odoo, push};
use serde_json::{Value, json};
use snapfzz_billing_core::errors::{WEBHOOK_PAYLOAD_INVALID, WEBHOOK_SIGNATURE_INVALID};
use snapfzz_billing_core::polar::{self, PaidOrder, PaymentEvent, Reason};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_edge as edge;
use worker::{Env, Request};

/// `POST /v1/webhooks/polar`.
pub async fn polar_http(req: &mut Request, env: &Env) -> ApiResult<Value> {
    let h = |n: &str| req.headers().get(n).ok().flatten().unwrap_or_default();
    let (id, ts, sig) = (
        h("webhook-id"),
        h("webhook-timestamp"),
        h("webhook-signature"),
    );
    let body = req
        .bytes()
        .await
        .map_err(|e| ApiError::new(&WEBHOOK_PAYLOAD_INVALID, e.to_string()))?;
    process_polar(env, &id, &ts, &sig, &body).await
}

/// Verify, deduplicate and apply one delivery.
pub async fn process_polar(
    env: &Env,
    id: &str,
    ts: &str,
    sig: &str,
    body: &[u8],
) -> ApiResult<Value> {
    let secret = edge::secret(env, "POLAR_WEBHOOK_SECRET")?;
    if !polar::verify(&secret, id, ts, sig, body, edge::now_ms() / 1000) {
        return Err(ApiError::of(&WEBHOOK_SIGNATURE_INVALID));
    }
    let db = push::db(env)?;
    if store::seen_event(&db, id).await? {
        return Ok(json!({ "duplicate": true }));
    }
    let event = polar::parse_event(body).map_err(|e| ApiError::new(&WEBHOOK_PAYLOAD_INVALID, e))?;
    let (ty, result) = match event {
        PaymentEvent::OrderPaid(o) => ("order.paid", order_paid(env, o).await?),
        PaymentEvent::SubscriptionCanceled {
            subscription,
            at_period_end,
        } => (
            "subscription.canceled",
            canceled(env, &subscription, at_period_end).await?,
        ),
        PaymentEvent::SubscriptionUncanceled { subscription } => (
            "subscription.uncanceled",
            set_flags(env, &subscription, Some(0), None).await?,
        ),
        PaymentEvent::SubscriptionPastDue { subscription } => (
            "subscription.past_due",
            set_flags(env, &subscription, None, Some("past_due")).await?,
        ),
        PaymentEvent::SubscriptionActive { subscription } => (
            "subscription.active",
            set_flags(env, &subscription, None, Some("active")).await?,
        ),
        PaymentEvent::Ignored(t) => {
            store::record_event(&db, "polar", id, &t, edge::now_ms()).await?;
            return Ok(json!({ "ignored": t }));
        }
    };
    store::record_event(&db, "polar", id, ty, edge::now_ms()).await?;
    Ok(result)
}

async fn order_paid(env: &Env, o: PaidOrder) -> ApiResult<Value> {
    let db = push::db(env)?;
    if o.reason == Reason::SubscriptionCycle {
        let sub = match &o.subscription {
            Some(r) => store::subscription_by_provider(&db, r).await?,
            None => None,
        };
        let sub = match (sub, &o.account_id) {
            (Some(s), _) => Some(s),
            (None, Some(a)) => store::subscription(&db, a).await?,
            _ => None,
        };
        return match sub {
            Some(s) => fulfil::renewal_paid(env, &s, &o.provider_order, o.amount_usd_cents).await,
            None => Ok(json!({ "ignored": "renewal for an unknown subscription" })),
        };
    }
    let order = match &o.order_id {
        Some(id) => store::order(&db, id).await?,
        None => None,
    };
    let Some(order) = order else {
        return Ok(json!({ "ignored": "order is not ours" }));
    };
    if o.account_id
        .as_deref()
        .is_some_and(|a| a != order.account_id)
    {
        return Err(ApiError::new(
            &WEBHOOK_PAYLOAD_INVALID,
            "Order belongs to another account.",
        ));
    }
    if o.amount_usd_cents != order.total_usd_cents {
        edge::log(
            "billing",
            "amount_differs",
            json!({ "order_id": order.id, "quoted": order.total_usd_cents, "paid": o.amount_usd_cents }),
        );
    }
    fulfil::fulfil_order(env, order, o.subscription).await
}

async fn find(env: &Env, subscription: &str) -> ApiResult<Option<SubRow>> {
    store::subscription_by_provider(&push::db(env)?, subscription).await
}

async fn canceled(env: &Env, subscription: &str, at_period_end: bool) -> ApiResult<Value> {
    let db = push::db(env)?;
    let Some(mut s) = find(env, subscription).await? else {
        return Ok(json!({ "ignored": "unknown subscription" }));
    };
    let now = edge::now_ms();
    if at_period_end {
        s.cancel_at_period_end = 1;
    } else {
        // Revoked: the plan ends now.
        s.status = "canceled".into();
        s.period_end = s.period_end.min(now);
    }
    s.updated_at = now;
    store::save_subscription(&db, &s).await?;
    push::push_settings(env, &s.account_id).await?;
    if !at_period_end {
        fulfil::run_period(env, &s, now).await?;
    }
    odoo::subscription_canceled(env, &s.account_id).await;
    Ok(json!({ "account_id": s.account_id, "cancel_at_period_end": at_period_end }))
}

async fn set_flags(
    env: &Env,
    subscription: &str,
    cancel: Option<i64>,
    status: Option<&str>,
) -> ApiResult<Value> {
    let db = push::db(env)?;
    let Some(mut s) = find(env, subscription).await? else {
        return Ok(json!({ "ignored": "unknown subscription" }));
    };
    if let Some(c) = cancel {
        s.cancel_at_period_end = c;
    }
    if let Some(st) = status {
        s.status = st.into();
    }
    s.updated_at = edge::now_ms();
    store::save_subscription(&db, &s).await?;
    push::push_settings(env, &s.account_id).await?;
    Ok(json!({ "account_id": s.account_id, "status": s.status }))
}
