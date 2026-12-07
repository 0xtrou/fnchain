//! Quotes, orders and checkouts for plans and top-ups.

use crate::provider;
use crate::store::{self, OrderRow, SubRow};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::entitlements::in_force;
use snapfzz_billing_core::errors::{ALREADY_SUBSCRIBED, HAS_SUBSCRIPTION};
use snapfzz_billing_core::quote::{Billing, PlanQuote, QuoteContext, quote_plan, quote_topup};
use snapfzz_shared_core::credits::{Credits, credits_str};
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::{ApiError, ApiResult, ids};
use snapfzz_shared_edge as edge;
use worker::{D1Database, Env, Request};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanInput {
    pub plan_id: String,
    pub billing: Billing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopupInput {
    /// Whole credits (`1000`) or a credit string (`"1000"`).
    pub credits: Credits,
}

/// The subscription that still counts, for promotion eligibility.
fn current(sub: &Option<SubRow>, now: i64) -> Option<&SubRow> {
    sub.as_ref().filter(|s| in_force(&s.view(), now))
}

/// A won next-invoice discount only applies at quote time with the dev
/// provider; with Polar it is settled as a refund when the payment arrives.
fn pending_bps(env: &Env, sub: &Option<SubRow>) -> i64 {
    if provider::dev_enabled(env) {
        sub.as_ref().map_or(0, |s| s.next_invoice_discount_bps)
    } else {
        0
    }
}

pub async fn quote(
    env: &Env,
    db: &D1Database,
    account: &str,
    input: &PlanInput,
) -> ApiResult<PlanQuote> {
    let now = edge::now_ms();
    let sub = store::subscription(db, account).await?;
    let ctx = QuoteContext {
        current_plan: current(&sub, now).map(|s| s.plan_id.as_str()),
        pending_discount_bps: pending_bps(env, &sub),
    };
    quote_plan(Pricing::get(), &input.plan_id, input.billing, now, &ctx)
}

/// The public `Quote`: `credits_month` as a credit string.
pub fn quote_json(q: &PlanQuote) -> Value {
    let mut v = serde_json::to_value(q).unwrap_or(Value::Null);
    v["credits_month"] = json!(credits_str(q.credits_month));
    v
}

pub async fn read_plan_input(req: &mut Request) -> ApiResult<PlanInput> {
    edge::read_small_json(req).await
}

/// Create a pending order for a plan.
pub async fn plan_order(
    env: &Env,
    db: &D1Database,
    account: &str,
    input: &PlanInput,
    source: &str,
) -> ApiResult<(OrderRow, PlanQuote)> {
    let now = edge::now_ms();
    let sub = store::subscription(db, account).await?;
    if let Some(s) = current(&sub, now)
        && s.status == "active"
        && s.cancel_at_period_end == 0
        && s.plan_id == input.plan_id
        && s.billing == input.billing.as_str()
    {
        return Err(ApiError::of(&ALREADY_SUBSCRIBED));
    }
    // One subscription per account (ADR-049): a plan in force changes through
    // the provider's subscription update, never a second checkout.
    if let Some(s) = current(&sub, now)
        && s.status != "canceled"
        && s.provider_ref.is_some()
    {
        return Err(ApiError::of(&HAS_SUBSCRIPTION)
            .with("plan_id", s.plan_id.clone())
            .with("billing", s.billing.clone()));
    }
    let q = quote(env, db, account, input).await?;
    let order = OrderRow {
        id: ids::id("ord", &edge::random::<12>()?),
        account_id: account.to_string(),
        kind: "subscription".into(),
        status: "pending".into(),
        plan_id: Some(q.plan_id.clone()),
        billing: Some(input.billing.as_str().into()),
        credits: Some(q.credits_month),
        list_usd_cents: q.list_usd_cents,
        discount_usd_cents: q.discount_usd_cents,
        total_usd_cents: q.total_usd_cents,
        promotion_id: q.promotion_id.clone(),
        promotion_months: q.promotion_months,
        next_invoice_discount_usd_cents: q.next_invoice_discount_usd_cents,
        provider: provider::current(env).into(),
        provider_ref: None,
        source: source.into(),
        created_at: now,
        updated_at: now,
        paid_at: None,
    };
    store::insert_order(db, &order).await?;
    Ok((order, q))
}

/// Create a pending order for a top-up.
pub async fn topup_order(
    env: &Env,
    db: &D1Database,
    account: &str,
    // Millicredits.
    credits: i64,
    source: &str,
) -> ApiResult<OrderRow> {
    let now = edge::now_ms();
    let q = quote_topup(Pricing::get(), credits)?;
    let order = OrderRow {
        id: ids::id("ord", &edge::random::<12>()?),
        account_id: account.to_string(),
        kind: "topup".into(),
        status: "pending".into(),
        plan_id: None,
        billing: None,
        credits: Some(q.credits),
        list_usd_cents: q.amount_usd_cents,
        discount_usd_cents: 0,
        total_usd_cents: q.amount_usd_cents,
        promotion_id: None,
        promotion_months: None,
        next_invoice_discount_usd_cents: 0,
        provider: provider::current(env).into(),
        provider_ref: None,
        source: source.into(),
        created_at: now,
        updated_at: now,
        paid_at: None,
    };
    store::insert_order(db, &order).await?;
    Ok(order)
}

/// Ask the provider for a checkout and remember its id on the order.
pub async fn start(
    env: &Env,
    db: &D1Database,
    order: &OrderRow,
    email: &str,
    success_url: &str,
) -> ApiResult<String> {
    let (ref_id, url) = provider::create_checkout(env, order, email, success_url).await?;
    if !ref_id.is_empty() {
        store::set_order_provider_ref(db, &order.id, &ref_id, edge::now_ms()).await?;
    }
    Ok(url)
}

pub fn app_success_url(env: &Env, order_id: &str) -> String {
    format!("{}/app/billing?order={order_id}", provider::web_origin(env))
}

pub fn checkout_json(url: &str, order: &OrderRow, quote: Option<&PlanQuote>) -> Value {
    match quote {
        Some(q) => json!({ "checkout_url": url, "order_id": order.id, "quote": quote_json(q) }),
        None => {
            json!({ "checkout_url": url, "order_id": order.id, "amount_usd_cents": order.total_usd_cents })
        }
    }
}
