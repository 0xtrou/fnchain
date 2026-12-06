//! Pay links (`GET /v1/pay/{token}`): what a link is for, and the checkout it
//! opens. The token is signed and stateless, so no row is read for it.

use crate::checkout::{self, PlanInput};
use crate::push;
use serde_json::{Value, json};
use snapfzz_billing_core::errors::PAY_LINK_INVALID;
use snapfzz_billing_core::paylink::{self, PayClaims};
use snapfzz_billing_core::quote::{Billing, quote_topup};
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::time::rfc3339;
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_edge as edge;
use worker::Env;

fn claims(env: &Env, token: &str) -> ApiResult<PayClaims> {
    let key = paylink::derive_key(&edge::secret(env, "INTERNAL_SECRET")?);
    paylink::verify(&key, token, edge::now_ms()).map_err(|_| ApiError::of(&PAY_LINK_INVALID))
}

/// `GET /v1/pay/{token}`.
pub async fn info(env: &Env, token: &str) -> ApiResult<Value> {
    let c = claims(env, token)?;
    let who = push::account_info(env, &c.acc)
        .await
        .map_err(|_| ApiError::of(&PAY_LINK_INVALID))?;
    let email = who
        .pointer("/account/email")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let db = push::db(env)?;
    let mut out = json!({ "kind": c.kind, "account_email_hint": paylink::email_hint(email), "expires_at": rfc3339(c.exp) });
    if c.kind == "topup" {
        let q = quote_topup(
            snapfzz_shared_core::pricing::Pricing::get(),
            c.credits.unwrap_or(0),
        )?;
        out["credits"] = json!(credits_str(q.credits));
        out["amount_usd_cents"] = json!(q.amount_usd_cents);
    } else {
        let input = plan_input(&c)?;
        let q = checkout::quote(env, &db, &c.acc, &input).await?;
        out["plan_id"] = json!(q.plan_id);
        out["billing"] = json!(input.billing.as_str());
        out["amount_usd_cents"] = json!(q.total_usd_cents);
        out["quote"] = checkout::quote_json(&q);
    }
    Ok(out)
}

fn plan_input(c: &PayClaims) -> ApiResult<PlanInput> {
    let plan_id = c
        .plan
        .clone()
        .ok_or_else(|| ApiError::of(&PAY_LINK_INVALID))?;
    let billing = c
        .billing
        .as_deref()
        .and_then(Billing::parse)
        .unwrap_or(Billing::Month);
    Ok(PlanInput { plan_id, billing })
}

/// `POST /v1/pay/{token}/checkout`.
pub async fn checkout(env: &Env, token: &str) -> ApiResult<Value> {
    let c = claims(env, token)?;
    let who = push::account_info(env, &c.acc)
        .await
        .map_err(|_| ApiError::of(&PAY_LINK_INVALID))?;
    let email = who
        .pointer("/account/email")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let db = push::db(env)?;
    let source = "pay_link";
    if c.kind == "topup" {
        let order = checkout::topup_order(env, &db, &c.acc, c.credits.unwrap_or(0), source).await?;
        let url = checkout::start(
            env,
            &db,
            &order,
            &email,
            &checkout::app_success_url(env, &order.id),
        )
        .await?;
        return Ok(checkout::checkout_json(&url, &order, None));
    }
    let (order, q) = checkout::plan_order(env, &db, &c.acc, &plan_input(&c)?, source).await?;
    let url = checkout::start(
        env,
        &db,
        &order,
        &email,
        &checkout::app_success_url(env, &order.id),
    )
    .await?;
    Ok(checkout::checkout_json(&url, &order, Some(&q)))
}
