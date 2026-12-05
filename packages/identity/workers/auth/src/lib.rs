//! `gbx-identity-auth`: sign-in, sessions and API keys (console-api.md §3),
//! plus internal endpoints for the gateway and billing.

mod email;
mod keys;
mod signin;

use gbx_shared_core::{ApiError, codes};
use gbx_shared_edge as edge;
use serde::Deserialize;
use worker::{Context, Env, Method, Request, Response, event};

pub const DOMAIN: &str = "identity";

/// Account row as stored.
#[derive(Debug, Deserialize)]
pub struct AccountRow {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub status: String,
    pub created_at: i64,
}

impl AccountRow {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id, "email": self.email, "name": self.name,
            "created_at": gbx_shared_core::time::rfc3339(self.created_at),
        })
    }
}

pub fn db(env: &Env) -> Result<worker::D1Database, ApiError> {
    env.d1("CORE").map_err(edge::internal("d1 binding CORE"))
}

/// The signed-in account for a dashboard request. Checks the session row, so
/// signing out takes effect at once.
pub async fn session_account(req: &Request, env: &Env) -> Result<AccountRow, ApiError> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    let secret = edge::secret(env, "SESSION_SECRET")?;
    let s = gbx_identity_core::verify_session(&secret, &token, edge::now_ms())?;
    let db = db(env)?;
    let row: Option<AccountRow> = edge::d1::first(
        &db,
        "SELECT a.id, a.email, a.name, a.status, a.created_at FROM session s JOIN account a ON a.id = s.account_id \
         WHERE s.id = ?1 AND s.account_id = ?2 AND s.revoked_at IS NULL AND s.expires_at > ?3",
        &[(&s.sid).into(), (&s.account_id).into(), edge::now_ms().into()],
    )
    .await?;
    let a = row.ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    if a.status != "active" {
        return Err(ApiError::new(
            &codes::FORBIDDEN,
            "This account is suspended.",
        ));
    }
    Ok(a)
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: Context) -> worker::Result<Response> {
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let path = req.path();
    let method = req.method();
    let result = route(&mut req, &env, &method, &path, &rid).await;
    let status = match &result {
        Ok(r) => r.status_code(),
        Err(e) => e.status(),
    };
    let code = result.as_ref().err().map(|e| e.code());
    edge::log(
        DOMAIN,
        "request",
        serde_json::json!({ "method": method.to_string(), "path": path, "status": status, "code": code,
            "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    edge::respond(result, &rid)
}

async fn route(
    req: &mut Request,
    env: &Env,
    method: &Method,
    path: &str,
    rid: &str,
) -> Result<Response, ApiError> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let out = |status: u16, v: serde_json::Value| {
        edge::json(status, &v, rid).map_err(edge::internal("response"))
    };
    match (method, parts.as_slice()) {
        (Method::Post, ["v1", "auth", "magic-link"]) => {
            out(200, signin::magic_link(req, env).await?)
        }
        (Method::Post, ["v1", "auth", "verify"]) => out(200, signin::verify(req, env).await?),
        (Method::Post, ["v1", "auth", "logout"]) => {
            signin::logout(req, env).await?;
            Ok(Response::empty()
                .map_err(edge::internal("response"))?
                .with_status(204))
        }
        (Method::Get, ["v1", "me"]) => {
            let a = session_account(req, env).await?;
            out(200, serde_json::json!({ "account": a.to_json() }))
        }
        (Method::Get, ["v1", "keys"]) => out(200, keys::list(req, env).await?),
        (Method::Post, ["v1", "keys"]) => out(201, keys::create(req, env).await?),
        (Method::Post, ["v1", "keys", id, "roll"]) => out(200, keys::roll(req, env, id).await?),
        (Method::Delete, ["v1", "keys", id]) => out(200, keys::revoke(req, env, id).await?),
        (Method::Post, ["internal", "keys", "lookup"]) => {
            edge::require_internal(req, env)?;
            out(200, keys::lookup(req, env).await?)
        }
        (Method::Post, ["internal", "sessions", "verify"]) => {
            // Other Workers forward the dashboard's bearer token here.
            edge::require_internal(req, env)?;
            let a = session_account(req, env).await?;
            out(200, serde_json::json!({ "account": a.to_json() }))
        }
        (Method::Get, ["internal", "accounts", id]) => {
            edge::require_internal(req, env)?;
            let db = db(env)?;
            let a: Option<AccountRow> = edge::d1::first(
                &db,
                "SELECT id, email, name, status, created_at FROM account WHERE id = ?1",
                &[(*id).into()],
            )
            .await?;
            let a = a.ok_or_else(|| ApiError::of(&codes::NOT_FOUND))?;
            out(
                200,
                serde_json::json!({ "account": a.to_json(), "status": a.status }),
            )
        }
        (Method::Get, ["health"]) => out(
            200,
            serde_json::json!({ "ok": true, "version": gbx_shared_core::VERSION }),
        ),
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}
