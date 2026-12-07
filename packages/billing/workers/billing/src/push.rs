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
        Err(do_error(status, &v))
    }
}

/// An AccountDO error: billing's own codes (such as `jackpot.cooldown`) are kept
/// with their details (MEM-034); platform codes go through the shared registry.
fn do_error(status: u16, v: &Value) -> ApiError {
    let code = v
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("");
    let base = edge::remote_error(status, v);
    match snapfzz_billing_core::errors::ALL
        .iter()
        .find(|d| d.code == code)
    {
        Some(def) => {
            let mut e = ApiError::new(def, base.message.clone());
            e.extra = base.extra;
            if let Some(f) = v.pointer("/error/field").and_then(Value::as_str) {
                e = e.with_field(f);
            }
            e
        }
        None => base,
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
/// on every purchase, renewal and benefit or draw change.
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

/// The signed-in account of a dashboard or CLI request, through identity.
pub struct Who {
    pub id: String,
    pub email: String,
    /// The CLI connection, when the request came from the Snapfzz CLI (ADR-036).
    pub cli_grant: Option<String>,
    /// Identity says the email address was verified (the free jackpot needs it).
    pub email_verified: bool,
    /// Why identity gives this account no free grants (DEC-072): `disposable_email` or
    /// `same_mailbox`. `None` when it gets them.
    pub free_grants_block: Option<String>,
}

#[derive(Deserialize)]
struct AccountBody {
    account: AccountJson,
    #[serde(default)]
    auth: AuthJson,
}
#[derive(Deserialize)]
struct AccountJson {
    id: String,
    email: String,
    #[serde(default)]
    email_verified: bool,
    /// Missing (an identity Worker from before DEC-072) counts as no free grants.
    #[serde(default)]
    free_grants: bool,
    #[serde(default)]
    free_grants_block: Option<String>,
}
#[derive(Deserialize, Default)]
struct AuthJson {
    #[serde(default)]
    via: String,
    #[serde(default)]
    connection_id: Option<String>,
}

pub async fn session_account(req: &Request, env: &Env) -> ApiResult<Who> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    let reply = edge::call(
        env,
        InternalCall {
            binding: "AUTH",
            method: Method::Post,
            path: "/internal/principal".into(),
            body: None,
            headers: vec![("Authorization", format!("Bearer {token}"))],
        },
    )
    .await?;
    if let Some(e) = snapfzz_security_core::errors::forwarded(&reply.body) {
        return Err(e);
    }
    let v = reply.into_result()?;
    let b: AccountBody =
        serde_json::from_value(v).map_err(|_| ApiError::of(&codes::INVALID_SESSION))?;
    let cli_grant = if b.auth.via == "cli" {
        Some(
            b.auth
                .connection_id
                .ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?,
        )
    } else {
        None
    };
    Ok(Who {
        id: b.account.id,
        email: b.account.email,
        cli_grant,
        email_verified: b.account.email_verified,
        free_grants_block: match (b.account.free_grants, b.account.free_grants_block) {
            (true, _) => None,
            (false, Some(why)) => Some(why),
            (false, None) => Some("unknown".into()),
        },
    })
}

/// A plan change, top-up or cancel from the CLI needs an approval the person
/// gave on the website for exactly this change; identity checks and uses it.
pub async fn approved(
    req: &Request,
    env: &Env,
    who: &Who,
    action: &str,
    payload: Value,
) -> ApiResult<()> {
    let Some(grant) = &who.cli_grant else {
        return Ok(());
    };
    let approval_id = req
        .headers()
        .get("Snapfzz-Approval")
        .ok()
        .flatten()
        .unwrap_or_default();
    let reply = edge::call(
        env,
        InternalCall {
            binding: "AUTH",
            method: Method::Post,
            path: "/internal/approvals/consume".into(),
            body: Some(serde_json::json!({
                "account_id": who.id, "grant_id": grant, "approval_id": approval_id.trim(),
                "action": action, "payload": payload,
            })),
            headers: vec![],
        },
    )
    .await?;
    if reply.ok() {
        return Ok(());
    }
    // Identity's approval codes are not in the platform registry; keep them as sent.
    let code = reply
        .body
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("");
    let message = reply
        .body
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("");
    match snapfzz_identity_core::errors::ALL
        .iter()
        .find(|d| d.code == code)
    {
        Some(def) => Err(ApiError::new(def, message.to_string())),
        None => Err(reply
            .into_result()
            .err()
            .unwrap_or_else(|| ApiError::of(&codes::INTERNAL))),
    }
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
