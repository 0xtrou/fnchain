//! Approval requests for sensitive changes from the CLI (ADR-036).
//!
//! - `POST /v1/approvals {action, payload}`: CLI only. Files a request.
//! - `GET /v1/approvals`, `GET /v1/approvals/{id}`: CLI or website.
//! - `POST /v1/approvals/{id}/approve|deny`: website session only.
//! - `DELETE /v1/approvals/{id}`: cancel a pending or unused request.
//! - `POST /internal/approvals/consume`: for billing's own actions.

use crate::oauth::web_origin;
use crate::principal::{Via, consume, principal};
use crate::{db, session_account};
use fnchain_identity_core::approvals::{self as ap, Owner};
use fnchain_identity_core::errors::{
    APPROVAL_NOT_FOUND, APPROVAL_NOT_PENDING, APPROVAL_REQUIRED, TOO_MANY_APPROVALS,
};
use fnchain_shared_core::{ApiError, codes, ids, time};
use fnchain_shared_edge as edge;
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{Env, Request};

#[derive(Deserialize)]
struct Row {
    id: String,
    grant_id: String,
    client_name: Option<String>,
    action: String,
    payload: String,
    summary: String,
    status: String,
    created_at: i64,
    expires_at: i64,
    decided_at: Option<i64>,
    used_at: Option<i64>,
}

const COLS: &str = "p.id, p.grant_id, g.client_name, p.action, p.payload, p.summary, p.status, \
                    p.created_at, p.expires_at, p.decided_at, p.used_at";
const FROM: &str = "approval p LEFT JOIN agent_grant g ON g.id = p.grant_id";

fn url(env: &Env, id: &str) -> String {
    format!("{}/app/approvals/{id}", web_origin(env))
}

impl Row {
    fn to_json(&self, env: &Env, now: i64) -> Value {
        let payload: Value = serde_json::from_str(&self.payload).unwrap_or(Value::Null);
        json!({
            "id": self.id, "action": self.action, "summary": self.summary, "payload": payload,
            "status": ap::state_at(&self.status, self.expires_at, now),
            "connection": { "id": self.grant_id, "name": self.client_name },
            "created_at": time::rfc3339(self.created_at),
            "expires_at": time::rfc3339(self.expires_at),
            "decided_at": self.decided_at.map(time::rfc3339),
            "used_at": self.used_at.map(time::rfc3339),
            "url": url(env, &self.id),
        })
    }
}

async fn get_row(env: &Env, account_id: &str, id: &str) -> Result<Row, ApiError> {
    let row: Option<Row> = edge::d1::first(
        &db(env)?,
        &format!("SELECT {COLS} FROM {FROM} WHERE p.id = ?1 AND p.account_id = ?2"),
        &[id.into(), account_id.into()],
    )
    .await?;
    row.ok_or_else(|| ApiError::of(&APPROVAL_NOT_FOUND))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateInput {
    action: String,
    #[serde(default)]
    payload: Value,
}

#[derive(Deserialize)]
struct Count {
    n: i64,
}

/// `POST /v1/approvals`
pub async fn create(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let p = principal(req, env).await?;
    let Via::Cli { grant_id, .. } = &p.via else {
        return Err(ApiError::new(
            &codes::CONFLICT,
            "Signed in on the website, changes need no approval. Make the change directly.",
        ));
    };
    let input: CreateInput = edge::read_small_json(req).await?;
    let change = ap::change(&input.action, &input.payload)?;
    let db = db(env)?;
    let now = edge::now_ms();
    let pending: Option<Count> = edge::d1::first(
        &db,
        "SELECT COUNT(*) AS n FROM approval WHERE account_id = ?1 AND status = 'pending' AND expires_at > ?2",
        &[(&p.account.id).into(), now.into()],
    )
    .await?;
    if pending.map_or(0, |c| c.n) >= ap::MAX_PENDING {
        return Err(ApiError::of(&TOO_MANY_APPROVALS));
    }
    let id = ids::id("apr", &edge::random::<12>()?);
    edge::d1::run(
        &db,
        "INSERT INTO approval (id, account_id, grant_id, action, payload, payload_hash, summary, status, created_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', ?8, ?9)",
        &[
            (&id).into(),
            (&p.account.id).into(),
            grant_id.into(),
            change.action.into(),
            (&change.canonical()).into(),
            (&change.hash()).into(),
            (&change.summary()).into(),
            now.into(),
            (now + ap::PENDING_TTL_MS).into(),
        ],
    )
    .await?;
    edge::log(
        crate::DOMAIN,
        "approval.requested",
        json!({ "approval_id": id, "action": change.action }),
    );
    let row = get_row(env, &p.account.id, &id).await?;
    Ok(json!({ "approval": row.to_json(env, now) }))
}

/// `GET /v1/approvals`: the latest 50.
pub async fn list(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let p = principal(req, env).await?;
    let rows: Vec<Row> = edge::d1::all(
        &db(env)?,
        &format!(
            "SELECT {COLS} FROM {FROM} WHERE p.account_id = ?1 ORDER BY p.created_at DESC LIMIT 50"
        ),
        &[(&p.account.id).into()],
    )
    .await?;
    let now = edge::now_ms();
    Ok(json!({ "approvals": rows.iter().map(|r| r.to_json(env, now)).collect::<Vec<_>>() }))
}

/// `GET /v1/approvals/{id}`
pub async fn get(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let p = principal(req, env).await?;
    let row = get_row(env, &p.account.id, id).await?;
    Ok(json!({ "approval": row.to_json(env, edge::now_ms()) }))
}

/// `POST /v1/approvals/{id}/approve|deny`: signed in on the website only. An
/// approval for a connection that was disconnected cannot be given.
pub async fn decide(req: &Request, env: &Env, id: &str, approve: bool) -> Result<Value, ApiError> {
    let a = session_account(req, env).await?;
    let now = edge::now_ms();
    let (status, expires) = if approve {
        ("approved", now + ap::APPROVED_TTL_MS)
    } else {
        ("denied", now)
    };
    let n = edge::d1::run(
        &db(env)?,
        "UPDATE approval SET status = ?3, decided_at = ?4, expires_at = ?5 \
         WHERE id = ?1 AND account_id = ?2 AND status = 'pending' AND expires_at > ?4 \
         AND grant_id IN (SELECT id FROM agent_grant WHERE revoked_at IS NULL)",
        &[
            id.into(),
            (&a.id).into(),
            status.into(),
            now.into(),
            expires.into(),
        ],
    )
    .await?;
    let row = get_row(env, &a.id, id).await?;
    if n != 1 {
        return Err(ApiError::of(&APPROVAL_NOT_PENDING));
    }
    edge::log(
        crate::DOMAIN,
        "approval.decided",
        json!({ "approval_id": id, "status": status }),
    );
    Ok(json!({ "approval": row.to_json(env, now) }))
}

/// `DELETE /v1/approvals/{id}`: the CLI cancels its own requests; the website any.
pub async fn cancel(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let p = principal(req, env).await?;
    let grant = match &p.via {
        Via::Cli { grant_id, .. } => Some(grant_id.as_str()),
        Via::Session => None,
    };
    let now = edge::now_ms();
    let n = edge::d1::run(
        &db(env)?,
        "UPDATE approval SET status = 'cancelled', decided_at = COALESCE(decided_at, ?3) \
         WHERE id = ?1 AND account_id = ?2 AND status IN ('pending', 'approved') AND expires_at > ?3 \
         AND (?4 IS NULL OR grant_id = ?4)",
        &[id.into(), (&p.account.id).into(), now.into(), grant.into()],
    )
    .await?;
    let row = get_row(env, &p.account.id, id).await?;
    if n != 1 {
        return Err(ApiError::of(&APPROVAL_NOT_PENDING));
    }
    Ok(json!({ "approval": row.to_json(env, now) }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConsumeInput {
    account_id: String,
    grant_id: String,
    approval_id: String,
    action: String,
    #[serde(default)]
    payload: Value,
}

/// Internal: billing uses an approval for one of its own actions.
pub async fn consume_internal(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: ConsumeInput = edge::read_internal_json(req, env, edge::MAX_SMALL_BODY).await?;
    let change = ap::change(&input.action, &input.payload)?;
    if input.approval_id.is_empty() {
        return Err(ApiError::new(
            &APPROVAL_REQUIRED,
            format!(
                "{} needs your approval. Request it with POST /v1/approvals.",
                change.action
            ),
        ));
    }
    if ap::action(change.action)?.owner != Owner::Billing {
        return Err(ApiError::invalid(
            "action",
            "Identity actions are consumed by identity.",
        ));
    }
    consume(
        env,
        &input.account_id,
        &input.grant_id,
        &input.approval_id,
        &change,
    )
    .await?;
    Ok(json!({ "ok": true }))
}

/// Internal: who a dashboard or CLI bearer token belongs to, for usage and billing.
pub async fn principal_internal(req: &Request, env: &Env) -> Result<Value, ApiError> {
    edge::require_internal(req, env)?;
    let p = principal(req, env).await?;
    let mut account = p.account.to_json();
    // Every account is created from a verified email: a magic link sent to it, or a
    // Google, Apple or X sign-in whose provider says it is verified (signin.rs, social.rs).
    account["email_verified"] = true.into();
    // Free test credits and the free jackpot: once per mailbox, not for a disposable address
    // (DEC-072). Billing refuses a spin when `free_grants` is false.
    let block = crate::free_grants::block(&crate::db(env)?, &p.account).await?;
    account["free_grants"] = block.is_none().into();
    account["free_grants_block"] = block.map(|b| b.as_str()).into();
    Ok(json!({ "account": account, "auth": p.auth_json() }))
}
