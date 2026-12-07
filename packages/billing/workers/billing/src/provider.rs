//! Payment providers (FR-BL-1): Polar in production, a dev provider locally.
//! Both end in the same webhook handler (`webhooks::process_polar`), so what
//! runs in dev is what runs with real money.

use crate::store::OrderRow;
use serde_json::{Value, json};
use snapfzz_billing_core::errors::{CHECKOUT_UNAVAILABLE, PLAN_CHANGE_FAILED};
use snapfzz_billing_core::quote::Billing;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_core::ApiResult;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_edge::{self as edge};
use worker::{Env, Method};

pub const DEV: &str = "dev";
pub const POLAR: &str = "polar";

/// The dev provider needs dev mode (`ENVIRONMENT=dev` and `DEV_MODE=1`) and
/// `DEV_PAYMENTS=1`. An unknown environment counts as not dev.
pub fn dev_enabled(env: &Env) -> bool {
    edge::dev_mode(env).unwrap_or(false) && edge::var(env, "DEV_PAYMENTS").as_deref() == Some("1")
}

/// The provider new checkouts use.
pub fn current(env: &Env) -> &'static str {
    if dev_enabled(env) { DEV } else { POLAR }
}

pub fn web_origin(env: &Env) -> String {
    edge::var(env, "WEB_ORIGIN")
        .unwrap_or_else(|| "http://127.0.0.1:3000".into())
        .trim_end_matches('/')
        .to_string()
}

fn billing_origin(env: &Env) -> String {
    edge::var(env, "BILLING_ORIGIN")
        .unwrap_or_else(|| "http://127.0.0.1:8789".into())
        .trim_end_matches('/')
        .to_string()
}

pub fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Create a checkout for an order and return the URL to send the person to.
/// `success_url` is where the provider sends them after paying.
pub async fn create_checkout(
    env: &Env,
    order: &OrderRow,
    email: &str,
    success_url: &str,
) -> ApiResult<(String, String)> {
    if order.provider == DEV {
        let url = format!(
            "{}/dev/checkout/{}?return={}",
            billing_origin(env),
            order.id,
            urlencode(success_url)
        );
        return Ok((order.id.clone(), url));
    }
    polar_checkout(env, order, email, success_url).await
}

fn env_key(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// The env var that holds the Polar product for a purchase.
fn product_var(kind: &str, plan: &str, billing: &str) -> String {
    match kind {
        "subscription" => format!("POLAR_PRODUCT_{}_{}", env_key(plan), env_key(billing)),
        _ => "POLAR_PRODUCT_TOPUP".to_string(),
    }
}

/// The Polar product a payment for this purchase must be for.
pub fn expected_product(env: &Env, kind: &str, plan: &str, billing: &str) -> Option<String> {
    edge::var(env, &product_var(kind, plan, billing)).filter(|v| !v.is_empty())
}

fn unavailable(message: impl Into<String>) -> ApiError {
    ApiError::new(&CHECKOUT_UNAVAILABLE, message)
}

async fn polar_checkout(
    env: &Env,
    order: &OrderRow,
    email: &str,
    success_url: &str,
) -> ApiResult<(String, String)> {
    let token = edge::secret(env, "POLAR_ACCESS_TOKEN")
        .map_err(|_| unavailable("Polar is not configured."))?;
    let base = edge::var(env, "POLAR_API_BASE").unwrap_or_else(|| "https://api.polar.sh".into());
    let billing = order.billing.clone().unwrap_or_default();
    let product_var = product_var(
        &order.kind,
        order.plan_id.as_deref().unwrap_or_default(),
        &billing,
    );
    let product = edge::var(env, &product_var)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| unavailable(format!("No Polar product is set for {product_var}.")))?;
    let mut body = json!({
        "products": [product],
        "external_customer_id": order.account_id,
        "customer_email": email,
        "success_url": success_url,
        // Prices and discounts are chosen by the quote, never typed at checkout.
        "allow_discount_codes": false,
        "metadata": {
            "order_id": order.id, "account_id": order.account_id, "kind": order.kind,
            "plan_id": order.plan_id, "billing": order.billing, "credits": order.credits,
        },
    });
    // Polar metadata values must be strings, numbers or booleans: a top-up has no plan or period.
    if let Some(meta) = body["metadata"].as_object_mut() {
        meta.retain(|_, v| !v.is_null());
    }
    if order.kind == "topup" {
        body["amount"] = json!(order.total_usd_cents);
    }
    if let Some(promo) = &order.promotion_id {
        // A promotion changes the price, so Polar needs the matching discount;
        // charging full price after quoting less would be worse than failing.
        let var = format!("POLAR_DISCOUNT_{}_{}", env_key(promo), env_key(&billing));
        let id = edge::var(env, &var)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| unavailable(format!("No Polar discount is set for {var}.")))?;
        body["discount_id"] = json!(id);
    }
    let headers = [
        ("Authorization", format!("Bearer {token}")),
        ("Content-Type", "application/json".to_string()),
        ("Polar-Version", "2026-10".to_string()),
    ];
    let (status, text) = edge::https(
        Method::Post,
        &format!("{}/v1/checkouts/", base.trim_end_matches('/')),
        &headers,
        Some(body.to_string()),
    )
    .await
    .map_err(|e| unavailable(format!("Polar did not answer: {}", e.message)))?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        edge::log(
            "billing",
            "polar_checkout_failed",
            json!({ "status": status, "order_id": order.id }),
        );
        return Err(unavailable(format!(
            "Polar refused the checkout ({status})."
        )));
    }
    let id = v
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let url = v
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| unavailable("Polar sent no checkout URL."))?
        .to_string();
    Ok((id, url))
}

/// A Polar id as it sits in a URL path: letters, digits, `-` and `_`, nothing else.
fn safe_ref(r: &str) -> bool {
    !r.is_empty()
        && r.len() <= 64
        && r.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// One call to the Polar API: the status and the JSON reply (`Null` when the
/// body is not JSON). Only plain ids may be in `path`.
async fn polar_call(
    env: &Env,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> ApiResult<(u16, Value)> {
    let token = edge::secret(env, "POLAR_ACCESS_TOKEN")
        .map_err(|_| unavailable("Polar is not configured."))?;
    let base = edge::var(env, "POLAR_API_BASE").unwrap_or_else(|| "https://api.polar.sh".into());
    let headers = [
        ("Authorization", format!("Bearer {token}")),
        ("Content-Type", "application/json".to_string()),
        ("Polar-Version", "2026-10".to_string()),
    ];
    let (status, text) = edge::https(
        method,
        &format!("{}{path}", base.trim_end_matches('/')),
        &headers,
        body.map(|b| b.to_string()),
    )
    .await
    .map_err(|e| unavailable(format!("Polar did not answer: {}", e.message)))?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

fn sub_path(subscription_ref: &str) -> ApiResult<String> {
    if !safe_ref(subscription_ref) {
        return Err(unavailable("The subscription reference is not valid."));
    }
    Ok(format!("/v1/subscriptions/{subscription_ref}"))
}

/// Ask Polar to cancel a subscription at the end of its period.
pub async fn polar_cancel(env: &Env, subscription_ref: &str) -> ApiResult<()> {
    let body = json!({ "cancel_at_period_end": true });
    let (status, _) =
        polar_call(env, Method::Patch, &sub_path(subscription_ref)?, Some(body)).await?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(unavailable(format!(
            "Polar refused the cancellation ({status})."
        )))
    }
}

/// The Polar subscription object.
pub async fn polar_subscription(env: &Env, subscription_ref: &str) -> ApiResult<Value> {
    let (status, v) = polar_call(env, Method::Get, &sub_path(subscription_ref)?, None).await?;
    if (200..300).contains(&status) {
        Ok(v)
    } else {
        Err(unavailable(format!(
            "Polar did not return the subscription ({status})."
        )))
    }
}

/// Update a Polar subscription (`PATCH /v1/subscriptions/{id}`): a product
/// change with a proration behaviour, `pending_update: null`, or
/// `cancel_at_period_end`. Returns the updated subscription. A refusal (for
/// an upgrade, usually a declined card) leaves the subscription as it was.
pub async fn polar_update(env: &Env, subscription_ref: &str, body: Value) -> ApiResult<Value> {
    let (status, v) =
        polar_call(env, Method::Patch, &sub_path(subscription_ref)?, Some(body)).await?;
    if (200..300).contains(&status) {
        return Ok(v);
    }
    let detail = v
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    edge::log(
        "billing",
        "polar_update_failed",
        json!({ "status": status, "error": detail }),
    );
    Err(ApiError::new(
        &PLAN_CHANGE_FAILED,
        format!(
            "Polar refused the change ({status}{}).",
            if detail.is_empty() {
                String::new()
            } else {
                format!(", {detail}")
            }
        ),
    ))
}

/// The plan and period a Polar product sells, from the product variables.
pub fn product_plan(env: &Env, product_id: &str) -> Option<(String, Billing)> {
    Pricing::get().plans.iter().find_map(|p| {
        [Billing::Month, Billing::Year].into_iter().find_map(|b| {
            (expected_product(env, "subscription", &p.id, b.as_str()).as_deref()
                == Some(product_id))
            .then(|| (p.id.clone(), b))
        })
    })
}

#[cfg(test)]
mod ref_tests {
    use super::safe_ref;

    #[test]
    fn only_plain_ids_go_into_a_polar_path() {
        assert!(safe_ref("0b6a4f1e-1d2c-4e0a-9f3b-aaaaaaaaaaaa"));
        assert!(safe_ref("sub_123"));
        for bad in [
            "",
            "../customers",
            "a/b",
            "a?x=1",
            "a#b",
            "a b",
            "a%2e",
            &"a".repeat(65),
        ] {
            assert!(!safe_ref(bad), "{bad:?}");
        }
    }
}
