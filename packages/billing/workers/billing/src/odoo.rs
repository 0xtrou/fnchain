//! Events for the Odoo admin app (`console-api.md` §7): queued in D1 and
//! delivered with retries, signed with `X-Fnchain-Signature`.

use crate::store::{self, OrderRow};
use crate::{fulfil, push};
use fnchain_shared_core::ApiResult;
use fnchain_shared_core::credits::MC_PER_CREDIT;
use fnchain_shared_core::time::rfc3339;
use fnchain_shared_edge as edge;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use worker::{Env, Method};

fn configured(env: &Env) -> Option<(String, String)> {
    let url = edge::var(env, "ODOO_WEBHOOK_URL").filter(|u| !u.is_empty())?;
    let secret = edge::secret(env, "ODOO_WEBHOOK_SECRET").ok()?;
    Some((url, secret))
}

/// `AdminAccount` of the console API.
pub async fn admin_account(env: &Env, account_id: &str) -> ApiResult<Value> {
    let db = push::db(env)?;
    let info = push::account_info(env, account_id).await?;
    let a = info.get("account").cloned().unwrap_or(Value::Null);
    let sub = store::subscription(&db, account_id).await?;
    // Odoo keeps whole credits (integer fields): millicredits rounded down.
    let state = push::live_state(env, account_id).await.ok();
    let credits = state
        .as_ref()
        .map_or(0, |s| s.total.div_euclid(MC_PER_CREDIT));
    let perks = state.as_ref().map_or(Value::Null, |s| s.perks_json());
    let (keys, last) = store::key_stats(&db, account_id).await;
    Ok(json!({
        "id": a.get("id"), "email": a.get("email"), "name": a.get("name"), "created_at": a.get("created_at"),
        "plan_id": sub.as_ref().map(|s| s.plan_id.clone()),
        "billing": sub.as_ref().map(|s| s.billing.clone()),
        "status": sub.as_ref().map_or("canceled", |s| s.status.as_str()),
        "credits_left": credits, "keys_active": keys, "last_call_at": last.map(rfc3339),
        // sla_percent and services say who gets the SLA and the dedicated engineer
        "perks": perks,
    }))
}

/// `AdminOrder`: the console `Order` with whole credits, as Odoo stores them.
pub fn admin_order(o: &OrderRow) -> Value {
    let mut v = o.json();
    v["account_id"] = json!(o.account_id);
    v["credits"] = json!(o.credits.map(|c| c.div_euclid(MC_PER_CREDIT)));
    v
}

async fn enqueue(env: &Env, ty: &str, data: Value) -> ApiResult<()> {
    if configured(env).is_none() {
        return Ok(());
    }
    let now = edge::now_ms();
    let id = fulfil::new_id("evt")?;
    let body = json!({ "id": id, "type": ty, "created_at": rfc3339(now), "data": data });
    edge::d1::run(
        &push::db(env)?,
        "INSERT INTO admin_outbox (id, body, attempts, next_attempt_at, created_at) VALUES (?1, ?2, 0, ?3, ?3)",
        &[(&id).into(), (&body.to_string()).into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Queue `order.paid`. A failure here never fails the payment.
pub async fn order_paid(env: &Env, o: &OrderRow) {
    let r = async {
        let account = admin_account(env, &o.account_id).await?;
        enqueue(
            env,
            "order.paid",
            json!({ "account": account, "order": admin_order(o) }),
        )
        .await
    }
    .await;
    if let Err(e) = r {
        edge::log(
            "billing",
            "odoo_enqueue_failed",
            json!({ "order_id": o.id, "error": e.message }),
        );
    }
}

pub async fn subscription_canceled(env: &Env, account_id: &str) {
    let r = async {
        let account = admin_account(env, account_id).await?;
        enqueue(env, "subscription.canceled", json!({ "account": account })).await
    }
    .await;
    if let Err(e) = r {
        edge::log(
            "billing",
            "odoo_enqueue_failed",
            json!({ "account_id": account_id, "error": e.message }),
        );
    }
}

fn sign(secret: &str, body: &str) -> String {
    let mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes()).map(|mut m| {
        m.update(body.as_bytes());
        hex::encode(m.finalize().into_bytes())
    });
    format!("sha256={}", mac.unwrap_or_default())
}

/// Deliver queued events that are due. Odoo answers 200 when it took the
/// event; anything else is retried with backoff.
pub async fn flush(env: &Env) -> ApiResult<i64> {
    let Some((url, secret)) = configured(env) else {
        return Ok(0);
    };
    let db = push::db(env)?;
    let now = edge::now_ms();
    #[derive(serde::Deserialize)]
    struct Row {
        id: String,
        body: String,
        attempts: i64,
    }
    let due: Vec<Row> = edge::d1::all(
        &db,
        "SELECT id, body, attempts FROM admin_outbox WHERE delivered_at IS NULL AND next_attempt_at <= ?1 ORDER BY next_attempt_at, created_at LIMIT 20",
        &[now.into()],
    )
    .await?;
    let mut sent = 0;
    for r in due {
        let headers = [
            ("Content-Type", "application/json".to_string()),
            ("X-Fnchain-Signature", sign(&secret, &r.body)),
        ];
        let ok = matches!(
            edge::https(Method::Post, &url, &headers, Some(r.body.clone())).await,
            Ok((200, _))
        );
        if ok {
            edge::d1::run(
                &db,
                "UPDATE admin_outbox SET delivered_at = ?2 WHERE id = ?1",
                &[(&r.id).into(), now.into()],
            )
            .await?;
            sent += 1;
        } else {
            let wait = (30_000i64 << r.attempts.min(7)).min(3_600_000);
            edge::d1::run(
                &db,
                "UPDATE admin_outbox SET attempts = attempts + 1, next_attempt_at = ?2 WHERE id = ?1",
                &[(&r.id).into(), (now + wait).into()],
            )
            .await?;
        }
    }
    Ok(sent)
}
