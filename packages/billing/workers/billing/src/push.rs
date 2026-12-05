//! Talking to the AccountDO and to identity: the settings push, grants,
//! balance reads, and dashboard sessions.

use crate::store;
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::entitlements::build_settings;
use snapfzz_billing_core::view::StateView;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::{ApiError, ApiResult, codes};
use snapfzz_shared_edge::{self as edge, InternalCall};
use worker::{D1Database, Env, Headers, Method, Request, RequestInit};

pub fn db(env: &Env) -> ApiResult<D1Database> {
    env.d1("CORE").map_err(edge::internal("d1 binding CORE"))
}

/// A call on the AccountDO stub for `{account}:{mode}`.
pub async fn do_call(
    env: &Env,
    account: &str,
    mode: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> ApiResult<Value> {
    let name = format!("{account}:{mode}");
    let ns = env
        .durable_object("ACCOUNTS")
        .map_err(edge::internal("durable object ACCOUNTS"))?;
    let stub = ns
        .get_by_name(&name)
        .map_err(edge::internal("durable object stub"))?;
    let headers = Headers::new();
    headers
        .set("Content-Type", "application/json")
        .map_err(edge::internal("header"))?;
    headers
        .set("X-Snapfzz-Account", &name)
        .map_err(edge::internal("header"))?;
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(headers);
    if let Some(b) = &body {
        init.with_body(Some(b.to_string().into()));
    }
    let req = Request::new_with_init(&format!("https://account.internal{path}"), &init)
        .map_err(edge::internal("request"))?;
    let mut res = stub
        .fetch_with_request(req)
        .await
        .map_err(|e| ApiError::upstream(format!("AccountDO: {e}")))?;
    let status = res.status_code();
    let text = res.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        Ok(v)
    } else {
        Err(edge::remote_error(status, &v))
    }
}

pub async fn live_state(env: &Env, account: &str) -> ApiResult<StateView> {
    let v = do_call(env, account, "live", Method::Get, "/state", None).await?;
    serde_json::from_value(v).map_err(|e| ApiError::internal(format!("AccountDO state: {e}")))
}

pub async fn test_state(env: &Env, account: &str) -> ApiResult<StateView> {
    let v = do_call(env, account, "test", Method::Get, "/state", None).await?;
    serde_json::from_value(v).map_err(|e| ApiError::internal(format!("AccountDO state: {e}")))
}

/// Ledger row first (D1 is the record, ADR-016), then the DO. Both are
/// idempotent on `ref`, so a retry after a failure in between is safe.
#[allow(clippy::too_many_arguments)]
pub async fn grant(
    env: &Env,
    account: &str,
    delta: i64,
    bucket: &str,
    reason: &str,
    ref_: &str,
    expires_at: Option<i64>,
    renew: Option<Value>,
) -> ApiResult<Value> {
    let now = edge::now_ms();
    let db = db(env)?;
    let ledger_reason = match reason {
        "renewal" | "grant" | "gacha" | "topup" | "refund" | "admin" | "expiry" => reason,
        _ => "grant",
    };
    store::ledger(
        &db,
        account,
        "live",
        delta,
        Some(bucket),
        ledger_reason,
        ref_,
        now,
    )
    .await?;
    let mut body = json!({ "delta": delta, "bucket": bucket, "reason": reason, "ref": ref_, "expires_at": expires_at });
    if let Some(r) = renew {
        body["renew"] = r;
    }
    do_call(env, account, "live", Method::Post, "/grant", Some(body)).await
}

/// Compute the account's settings from D1 and push them to the live DO. Runs
/// on every purchase, renewal and benefit, cap or draw change.
pub async fn push_settings(env: &Env, account: &str) -> ApiResult<()> {
    let now = edge::now_ms();
    let db = db(env)?;
    let p = Pricing::get();
    let sub = store::subscription(&db, account).await?;
    let ben = store::benefit_state(&db, account).await?;
    let trials = store::trials(&db, account, now).await?;
    let free = store::free_grants(&db, account, now).await?;
    let view = sub.as_ref().map(store::SubRow::view);
    let settings = build_settings(p, now, view.as_ref(), &ben.selected, &trials, &free);
    let body = serde_json::to_value(&settings).map_err(|e| ApiError::internal(e.to_string()))?;
    do_call(env, account, "live", Method::Post, "/settings", Some(body)).await?;
    Ok(())
}

/// The signed-in account of a dashboard request, through identity.
pub struct Who {
    pub id: String,
    pub email: String,
}

#[derive(Deserialize)]
struct AccountBody {
    account: AccountJson,
}
#[derive(Deserialize)]
struct AccountJson {
    id: String,
    email: String,
}

pub async fn session_account(req: &Request, env: &Env) -> ApiResult<Who> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    let reply = edge::call(
        env,
        InternalCall {
            binding: "AUTH",
            method: Method::Post,
            path: "/internal/sessions/verify".into(),
            body: None,
            headers: vec![("Authorization", format!("Bearer {token}"))],
        },
    )
    .await?;
    let v = reply.into_result()?;
    let b: AccountBody =
        serde_json::from_value(v).map_err(|_| ApiError::of(&codes::INVALID_SESSION))?;
    Ok(Who {
        id: b.account.id,
        email: b.account.email,
    })
}

/// Identity's record of an account (`GET /internal/accounts/{id}`).
pub async fn account_info(env: &Env, id: &str) -> ApiResult<Value> {
    let reply = edge::call(
        env,
        InternalCall {
            binding: "AUTH",
            method: Method::Get,
            path: format!("/internal/accounts/{id}"),
            body: None,
            headers: vec![],
        },
    )
    .await?;
    reply.into_result()
}
