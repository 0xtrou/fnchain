//! The dev payment provider (`DEV_PAYMENTS=1`): a checkout page with a Pay
//! button. Paying builds the same signed `order.paid` webhook Polar would send
//! and hands it to the same handler, so dev exercises the production path.

use crate::store::{self, OrderRow};
use crate::{provider, push, webhooks};
use fnchain_billing_core::errors::{DEV_PAYMENTS_OFF, ORDER_NOT_PAYABLE};
use fnchain_billing_core::polar;
use fnchain_billing_core::quote::{Billing, renewal_floor_cents};
use fnchain_shared_core::credits::credits_str;
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::time::rfc3339;
use fnchain_shared_core::{ApiError, ApiResult, codes};
use fnchain_shared_edge::{self as edge};
use serde_json::{Value, json};
use worker::{Env, Request, Response};

fn require_dev(env: &Env) -> ApiResult<()> {
    if provider::dev_enabled(env) {
        Ok(())
    } else {
        Err(ApiError::of(&DEV_PAYMENTS_OFF))
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn query(req: &Request, key: &str) -> Option<String> {
    req.url()
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.to_string())
}

/// Only http(s) return URLs, so the page cannot be used to run script.
fn safe_return(s: Option<String>, env: &Env) -> String {
    match s {
        Some(u) if u.starts_with("http://") || u.starts_with("https://") => u,
        _ => provider::web_origin(env),
    }
}

/// `GET /dev/checkout/{order}`.
pub async fn page(req: &Request, env: &Env, order_id: &str) -> ApiResult<Response> {
    require_dev(env)?;
    let db = push::db(env)?;
    let o = store::order(&db, order_id)
        .await?
        .ok_or_else(|| ApiError::of(&codes::NOT_FOUND))?;
    let back = safe_return(query(req, "return"), env);
    let what = match o.kind.as_str() {
        "topup" => format!("{} credits", credits_str(o.credits.unwrap_or(0))),
        _ => format!(
            "{} plan, billed by the {}",
            o.plan_id.clone().unwrap_or_default().to_uppercase(),
            o.billing.clone().unwrap_or_default()
        ),
    };
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>Dev checkout</title>\
         <body style=\"font:16px system-ui;max-width:28rem;margin:4rem auto\">\
         <h1>Dev checkout</h1><p>Order {id} ({status})</p><p>{what}</p><p><b>${dollars}.{cents:02}</b></p>\
         <form method=post action=\"/dev/checkout/{id}/pay\"><input type=hidden name=return value=\"{back}\">\
         <button style=\"font:inherit;padding:.6rem 1.2rem\">Pay</button></form></body>",
        id = escape(&o.id),
        status = escape(&o.status),
        what = escape(&what),
        dollars = o.total_usd_cents / 100,
        cents = o.total_usd_cents % 100,
        back = escape(&back),
    );
    let mut res = Response::from_html(html).map_err(edge::internal("response"))?;
    res.headers_mut()
        .set("Cache-Control", "no-store")
        .map_err(edge::internal("header"))?;
    Ok(res)
}

/// Send one signed webhook through the real handler.
pub async fn deliver(env: &Env, id: &str, body: &Value) -> ApiResult<Value> {
    let secret = edge::secret(env, "POLAR_WEBHOOK_SECRET")?;
    let ts = (edge::now_ms() / 1000).to_string();
    let raw = body.to_string();
    let sig = polar::sign(&secret, id, &ts, raw.as_bytes());
    webhooks::process_polar(env, id, &ts, &sig, raw.as_bytes()).await
}

fn order_event(o: &OrderRow, reason: &str) -> Value {
    json!({
        "type": "order.paid",
        "timestamp": rfc3339(edge::now_ms()),
        "data": {
            "id": format!("dev_po_{}", o.id),
            "billing_reason": reason,
            "net_amount": o.total_usd_cents,
            "total_amount": o.total_usd_cents,
            "tax_amount": 0,
            "currency": "usd",
            "checkout_id": o.provider_ref,
            "subscription_id": (o.kind == "subscription").then(|| format!("dev_sub_{}", o.account_id)),
            "metadata": { "order_id": o.id, "account_id": o.account_id, "kind": o.kind,
                "plan_id": o.plan_id, "billing": o.billing, "credits": o.credits },
            "customer": { "external_id": o.account_id },
        }
    })
}

/// `POST /dev/checkout/{order}/pay`: pays and sends the person back.
pub async fn pay(req: &mut Request, env: &Env, order_id: &str) -> ApiResult<Response> {
    require_dev(env)?;
    let back = safe_return(
        req.form_data()
            .await
            .ok()
            .and_then(|f| match f.get("return") {
                Some(worker::FormEntry::Field(v)) => Some(v),
                _ => None,
            }),
        env,
    );
    let db = push::db(env)?;
    let o = store::order(&db, order_id)
        .await?
        .ok_or_else(|| ApiError::of(&codes::NOT_FOUND))?;
    if o.status != "pending" {
        return Err(ApiError::of(&ORDER_NOT_PAYABLE));
    }
    let reason = if o.kind == "topup" {
        "purchase"
    } else {
        "subscription_create"
    };
    deliver(env, &format!("dev_evt_{}", o.id), &order_event(&o, reason)).await?;
    let to = format!("{back}{}paid=1", if back.contains('?') { "&" } else { "?" });
    Response::redirect_with_status(to.parse().map_err(edge::internal("url"))?, 303)
        .map_err(edge::internal("response"))
}

/// `POST /dev/renew` (signed in): the provider charges the next month, so the
/// subscription renews through the cycle webhook.
pub async fn renew(env: &Env, account: &str) -> ApiResult<Value> {
    require_dev(env)?;
    let db = push::db(env)?;
    let s = store::subscription(&db, account)
        .await?
        .ok_or_else(|| ApiError::of(&codes::NO_SUBSCRIPTION))?;
    // A downgrade scheduled for this cycle is charged at its new price.
    let next = crate::plan_change::scheduled(&db, account).await?;
    let (plan_id, billing, promo) = match &next {
        Some(c) => (c.to_plan.clone(), c.to_billing.clone(), None),
        None => (
            s.plan_id.clone(),
            s.billing.clone(),
            s.promotion_id.as_deref(),
        ),
    };
    let plan = Billing::parse(&billing)
        .and_then(|b| renewal_floor_cents(Pricing::get(), &plan_id, b, promo))
        .unwrap_or(0);
    let n = edge::now_ms();
    let body = json!({
        "type": "order.paid",
        "data": { "id": format!("dev_cycle_{account}_{n}"), "billing_reason": "subscription_cycle",
            "net_amount": plan, "total_amount": plan, "tax_amount": 0, "currency": "usd",
            "subscription_id": s.provider_ref,
            "metadata": { "account_id": account }, "customer": { "external_id": account } }
    });
    deliver(env, &format!("dev_evt_cycle_{account}_{n}"), &body).await
}
