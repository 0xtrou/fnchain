//! Payment webhooks. One handler for Polar and for the dev provider.

use crate::provider;
use crate::store::{self, SubRow};
use crate::{changes, dispute, fulfil, odoo, plan_change, push, refund};
use fnchain_billing_core::errors::{WEBHOOK_PAYLOAD_INVALID, WEBHOOK_SIGNATURE_INVALID};
use fnchain_billing_core::polar::{self, Expected, Mismatch, PaidOrder, PaymentEvent, Reason};
use fnchain_billing_core::quote::{Billing, renewal_floor_cents};
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_edge as edge;
use serde_json::{Value, json};
use worker::{Env, Request};

/// `POST /v1/webhooks/polar`.
pub async fn polar_http(req: &mut Request, env: &Env) -> ApiResult<Value> {
    let h = |n: &str| req.headers().get(n).ok().flatten().unwrap_or_default();
    let (id, ts, sig) = (
        h("webhook-id"),
        h("webhook-timestamp"),
        h("webhook-signature"),
    );
    let body = edge::read_body(req, edge::MAX_SMALL_BODY).await?;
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
        PaymentEvent::OrderPaid(o) => ("order.paid", order_paid(env, id, *o).await?),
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
        PaymentEvent::OrderRefunded(r) => {
            ("order.refunded", refund::order_refunded(env, *r).await?)
        }
        PaymentEvent::SubscriptionUpdated(u) => (
            "subscription.updated",
            plan_change::subscription_updated(env, *u).await?,
        ),
        PaymentEvent::Dispute(d) => ("dispute", dispute::dispute(env, *d).await?),
        PaymentEvent::Ignored(t) => {
            store::record_event(&db, "polar", id, &t, edge::now_ms()).await?;
            return Ok(json!({ "ignored": t }));
        }
    };
    store::record_event(&db, "polar", id, ty, edge::now_ms()).await?;
    Ok(result)
}

/// A payment that does not match what we quoted is not granted. It is logged
/// and recorded as a `payment_mismatch` webhook event, for review.
async fn mismatch(
    env: &Env,
    event_id: &str,
    o: &PaidOrder,
    order_id: Option<&str>,
    m: Mismatch,
) -> ApiResult<Value> {
    let db = push::db(env)?;
    edge::log(
        "billing",
        "payment_mismatch",
        json!({ "reason": m.code(), "order_id": order_id, "provider_order": o.provider_order,
            "event_id": event_id, "paid_net_cents": o.net_cents, "currency": o.currency,
            "detail": format!("{m:?}") }),
    );
    store::record_event(&db, "polar", event_id, "payment_mismatch", edge::now_ms()).await?;
    Ok(json!({ "payment_mismatch": m.code(), "granted": false }))
}

async fn order_paid(env: &Env, event_id: &str, o: PaidOrder) -> ApiResult<Value> {
    let db = push::db(env)?;
    match o.reason {
        Reason::SubscriptionCycle => return cycle_paid(env, event_id, o).await,
        // A plan change: the metadata is the subscription's first order, so
        // it is matched by the subscription, never by `order_id` (ADR-049).
        Reason::SubscriptionUpdate => return plan_change::update_paid(env, event_id, o).await,
        _ => {}
    }
    let order = match &o.order_id {
        Some(id) => store::order(&db, id).await?,
        None => None,
    };
    let Some(order) = order else {
        return Ok(json!({ "ignored": "order is not ours" }));
    };
    let oid = Some(order.id.as_str());
    // The account must be named, and be the one the order belongs to.
    if o.account_id.as_deref() != Some(order.account_id.as_str()) {
        return mismatch(env, event_id, &o, oid, Mismatch::Metadata("account_id")).await;
    }
    if order.provider == provider::DEV && !provider::dev_enabled(env) {
        return mismatch(env, event_id, &o, oid, Mismatch::Metadata("provider")).await;
    }
    let product = if order.provider == provider::DEV {
        None
    } else {
        let p = provider::expected_product(
            env,
            &order.kind,
            order.plan_id.as_deref().unwrap_or_default(),
            order.billing.as_deref().unwrap_or_default(),
        );
        if p.is_none() {
            return mismatch(env, event_id, &o, oid, Mismatch::Product).await;
        }
        p
    };
    let expected = Expected {
        kind: &order.kind,
        plan_id: order.plan_id.as_deref(),
        billing: order.billing.as_deref(),
        credits: order.credits,
        total_usd_cents: order.total_usd_cents,
        product_id: product.as_deref(),
        checkout_ref: order.provider_ref.as_deref(),
    };
    match polar::check_order(&o, &expected) {
        Ok(0) => {}
        Ok(extra) => edge::log(
            "billing",
            "payment_over_quote",
            json!({ "order_id": order.id, "extra_cents": extra }),
        ),
        Err(m) => return mismatch(env, event_id, &o, oid, m).await,
    }
    let (account, id) = (order.account_id.clone(), order.id.clone());
    let out = fulfil::fulfil_order(env, order, o.subscription).await?;
    changes::map_provider_order(&db, &o.provider_order, &id, &account, edge::now_ms()).await?;
    Ok(out)
}

/// A subscription cycle has no order of ours: the subscription is found by the
/// provider's reference, and the payment must reach the price the pricing
/// config gives for its plan and period.
async fn cycle_paid(env: &Env, event_id: &str, o: PaidOrder) -> ApiResult<Value> {
    let db = push::db(env)?;
    let sub = match &o.subscription {
        Some(r) => store::subscription_by_provider(&db, r).await?,
        None => None,
    };
    let sub = match (sub, &o.account_id) {
        (Some(s), _) => Some(s),
        (None, Some(a)) => store::subscription(&db, a).await?,
        _ => None,
    };
    let Some(s) = sub else {
        return Ok(json!({ "ignored": "renewal for an unknown subscription" }));
    };
    let other_account = o.account_id.as_deref().is_some_and(|a| a != s.account_id);
    let other_sub = matches!((&o.subscription, &s.provider_ref), (Some(a), Some(b)) if a != b);
    if other_account || other_sub {
        return mismatch(env, event_id, &o, None, Mismatch::Metadata("subscription")).await;
    }
    let is_dev = s.provider.as_deref() == Some(provider::DEV);
    if is_dev && !provider::dev_enabled(env) {
        return mismatch(env, event_id, &o, None, Mismatch::Metadata("provider")).await;
    }
    // The plan this cycle is for: the product Polar charged (a downgrade
    // scheduled for this cycle moves it), or for dev the scheduled change.
    let target = if is_dev {
        plan_change::scheduled(&db, &s.account_id)
            .await?
            .and_then(|r| Billing::parse(&r.to_billing).map(|b| (r.to_plan, b)))
    } else {
        o.product_id
            .as_deref()
            .and_then(|p| provider::product_plan(env, p))
    };
    let current = Billing::parse(&s.billing).map(|b| (s.plan_id.clone(), b));
    let Some((plan_id, billing)) = target.or(current) else {
        return mismatch(env, event_id, &o, None, Mismatch::Metadata("plan_id")).await;
    };
    let same_plan = plan_id == s.plan_id && billing.as_str() == s.billing;
    let promotion = if same_plan {
        s.promotion_id.as_deref()
    } else {
        None
    };
    let Some(floor) = renewal_floor_cents(Pricing::get(), &plan_id, billing, promotion) else {
        return mismatch(env, event_id, &o, None, Mismatch::Metadata("plan_id")).await;
    };
    let product = if is_dev {
        None
    } else {
        let p = provider::expected_product(env, "subscription", &plan_id, billing.as_str());
        if p.is_none() {
            return mismatch(env, event_id, &o, None, Mismatch::Product).await;
        }
        p
    };
    let paid = match polar::check_renewal(&o, floor, product.as_deref()) {
        Ok(extra) => floor + extra,
        Err(m) => return mismatch(env, event_id, &o, None, m).await,
    };
    let out =
        fulfil::renewal_paid(env, &s, &plan_id, billing.as_str(), &o.provider_order, paid).await?;
    plan_change::applied_by_cycle(&db, &s.account_id, &plan_id, billing.as_str()).await?;
    Ok(out)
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
    if !polar::may_revive(&s.status) {
        return Ok(json!({ "ignored": "subscription is revoked" }));
    }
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
