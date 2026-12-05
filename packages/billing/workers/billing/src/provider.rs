//! Payment providers (FR-BL-1): Polar in production, a dev provider locally.
//! Both end in the same webhook handler (`webhooks::process_polar`), so what
//! runs in dev is what runs with real money.

use crate::store::OrderRow;
use serde_json::{Value, json};
use snapfzz_billing_core::errors::CHECKOUT_UNAVAILABLE;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_core::ApiResult;
use snapfzz_shared_edge::{self as edge};
use worker::{Env, Method};

pub const DEV: &str = "dev";
pub const POLAR: &str = "polar";

pub fn dev_enabled(env: &Env) -> bool {
    edge::var(env, "DEV_PAYMENTS").as_deref() == Some("1")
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
    let (product_var, billing) = match order.kind.as_str() {
        "subscription" => {
            let plan = order.plan_id.clone().unwrap_or_default();
            let billing = order.billing.clone().unwrap_or_default();
            (
                format!("POLAR_PRODUCT_{}_{}", env_key(&plan), env_key(&billing)),
                billing,
            )
        }
        _ => ("POLAR_PRODUCT_TOPUP".to_string(), String::new()),
    };
    let product = edge::var(env, &product_var)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| unavailable(format!("No Polar product is set for {product_var}.")))?;
    let mut body = json!({
        "products": [product],
        "external_customer_id": order.account_id,
        "customer_email": email,
        "success_url": success_url,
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

/// Ask Polar to cancel a subscription at the end of its period.
pub async fn polar_cancel(env: &Env, subscription_ref: &str) -> ApiResult<()> {
    let token = edge::secret(env, "POLAR_ACCESS_TOKEN")
        .map_err(|_| unavailable("Polar is not configured."))?;
    let base = edge::var(env, "POLAR_API_BASE").unwrap_or_else(|| "https://api.polar.sh".into());
    let headers = [
        ("Authorization", format!("Bearer {token}")),
        ("Content-Type", "application/json".to_string()),
        ("Polar-Version", "2026-10".to_string()),
    ];
    let (status, _) = edge::https(
        Method::Patch,
        &format!(
            "{}/v1/subscriptions/{subscription_ref}",
            base.trim_end_matches('/')
        ),
        &headers,
        Some(json!({ "cancel_at_period_end": true }).to_string()),
    )
    .await?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(unavailable(format!(
            "Polar refused the cancellation ({status})."
        )))
    }
}
