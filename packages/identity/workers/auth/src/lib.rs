//! `fnchain-identity-auth`: sign-in, sessions and API keys (console-api.md §3),
//! plus internal endpoints for the gateway and billing.

mod approvals;
mod cleanup;
mod connections;
mod device;
mod email;
mod free_grants;
mod keys;
mod oauth;
mod passkeys;
mod principal;
mod signin;
mod social;
mod token;
mod turnstile;

use fnchain_shared_core::{ApiError, codes};
use fnchain_shared_edge as edge;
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
            "created_at": fnchain_shared_core::time::rfc3339(self.created_at),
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
    if token.starts_with(principal::ACCESS_PREFIX) {
        return Err(ApiError::of(
            &fnchain_identity_core::errors::SESSION_REQUIRED,
        ));
    }
    let secret = edge::secret(env, "SESSION_SECRET")?;
    let s = fnchain_identity_core::verify_session(&secret, &token, edge::now_ms())?;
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
    // A ban also ends sessions that were open before it (ADR-033).
    fnchain_security_edge::refuse_account(env, &a.id).await?;
    Ok(a)
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    let path = req.path();
    // First: the edge guard (ADR-033).
    if let Some(mut res) =
        fnchain_security_edge::guard(&req, &env, &ctx, fnchain_security_edge::Surface::Auth).await
    {
        if path.starts_with("/oauth/") || path.starts_with("/.well-known/") {
            cors(&mut res)?;
        }
        return Ok(res);
    }
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let method = req.method();
    let result = match edge::check_environment(&env) {
        Ok(()) => route(&mut req, &env, &method, &path, &rid).await,
        Err(e) => Err(e),
    };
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
    let mut res = edge::respond(result, DOMAIN, &rid)?;
    if path.starts_with("/oauth/") || path.starts_with("/.well-known/") {
        cors(&mut res)?;
    }
    Ok(res)
}

/// Browser-based MCP clients call the metadata, registration and token
/// endpoints from another origin. No cookies are involved, so `*` is safe.
fn cors(res: &mut Response) -> worker::Result<()> {
    let h = res.headers_mut();
    h.set("Access-Control-Allow-Origin", "*")?;
    h.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")?;
    h.set(
        "Access-Control-Allow-Headers",
        "Content-Type, Authorization, MCP-Protocol-Version",
    )?;
    Ok(())
}

/// Token, registration and revocation answer in RFC 6749 shape. Other failures
/// (rate limit, internal) keep the platform shape.
fn oauth_reply(
    r: Result<serde_json::Value, ApiError>,
    status: u16,
    rid: &str,
) -> Result<Response, ApiError> {
    let wrap = |s: u16, v: &serde_json::Value| {
        let mut res = edge::json(s, v, rid).map_err(edge::internal("response"))?;
        res.headers_mut()
            .set("Pragma", "no-cache")
            .map_err(edge::internal("header"))?;
        Ok(res)
    };
    match r {
        Ok(v) => wrap(status, &v),
        Err(e) if e.code().starts_with("identity.oauth") => wrap(
            e.status(),
            &fnchain_identity_core::oauth::oauth_error_body(&e),
        ),
        Err(e) => Err(e),
    }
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
        (Method::Get, ["v1", "auth", "providers"]) => out(200, social::providers(env)),
        (Method::Get, ["v1", "auth", "social", p, "start"]) => social::start(req, env, p).await,
        (Method::Get, ["v1", "auth", "social", p, "callback"])
        | (Method::Post, ["v1", "auth", "social", p @ "apple", "callback"]) => {
            social::callback(req, env, p).await
        }
        (Method::Post, ["v1", "auth", "logout"]) => {
            signin::logout(req, env).await?;
            Ok(Response::empty()
                .map_err(edge::internal("response"))?
                .with_status(204))
        }
        (Method::Post, ["v1", "auth", "passkey", "options"]) => {
            out(200, passkeys::auth_options(req, env).await?)
        }
        (Method::Post, ["v1", "auth", "passkey", "verify"]) => {
            out(200, passkeys::auth_verify(req, env).await?)
        }
        (Method::Post, ["v1", "passkeys", "options"]) => {
            out(200, passkeys::register_options(req, env).await?)
        }
        (Method::Get, ["v1", "passkeys"]) => out(200, passkeys::list(req, env).await?),
        (Method::Post, ["v1", "passkeys"]) => out(201, passkeys::register(req, env).await?),
        (Method::Delete, ["v1", "passkeys", id]) => out(200, passkeys::delete(req, env, id).await?),
        (Method::Get, ["v1", "me"]) => {
            let p = principal::principal(req, env).await?;
            out(
                200,
                serde_json::json!({ "account": p.account.to_json(), "auth": p.auth_json() }),
            )
        }
        (Method::Get, ["v1", "approvals"]) => out(200, approvals::list(req, env).await?),
        (Method::Post, ["v1", "approvals"]) => out(201, approvals::create(req, env).await?),
        (Method::Get, ["v1", "approvals", id]) => out(200, approvals::get(req, env, id).await?),
        (Method::Post, ["v1", "approvals", id, "approve"]) => {
            out(200, approvals::decide(req, env, id, true).await?)
        }
        (Method::Post, ["v1", "approvals", id, "deny"]) => {
            out(200, approvals::decide(req, env, id, false).await?)
        }
        (Method::Delete, ["v1", "approvals", id]) => {
            out(200, approvals::cancel(req, env, id).await?)
        }
        (Method::Post, ["internal", "approvals", "consume"]) => {
            out(200, approvals::consume_internal(req, env).await?)
        }
        (Method::Post, ["internal", "principal"]) => {
            out(200, approvals::principal_internal(req, env).await?)
        }
        (Method::Get, ["v1", "keys"]) => out(200, keys::list(req, env).await?),
        (Method::Post, ["v1", "keys"]) => out(201, keys::create(req, env).await?),
        (Method::Post, ["v1", "keys", id, "roll"]) => out(200, keys::roll(req, env, id).await?),
        (Method::Delete, ["v1", "keys", id]) => out(200, keys::revoke(req, env, id).await?),
        (Method::Post, ["internal", "keys", "lookup"]) => out(200, keys::lookup(req, env).await?),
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
        (Method::Options, _)
            if path.starts_with("/oauth/") || path.starts_with("/.well-known/") =>
        {
            Ok(Response::empty()
                .map_err(edge::internal("response"))?
                .with_status(204))
        }
        (Method::Get, [".well-known", "oauth-authorization-server"]) => {
            out(200, oauth::metadata(env))
        }
        (Method::Post, ["oauth", "register"]) => {
            oauth_reply(oauth::register(req, env).await, 201, rid)
        }
        (Method::Post, ["oauth", "device_authorization"]) => {
            oauth_reply(device::start(req, env).await, 200, rid)
        }
        (Method::Post, ["oauth", "token"]) => oauth_reply(token::token(req, env).await, 200, rid),
        (Method::Get, ["v1", "oauth", "device"]) => out(200, device::info(req, env).await?),
        (Method::Post, ["v1", "oauth", "device"]) => out(200, device::decide(req, env).await?),
        (Method::Post, ["oauth", "revoke"]) => oauth_reply(token::revoke(req, env).await, 200, rid),
        (Method::Get, ["v1", "oauth", "authorize-info"]) => {
            out(200, oauth::authorize_info(req, env).await?)
        }
        (Method::Post, ["v1", "oauth", "authorize"]) => out(200, oauth::authorize(req, env).await?),
        (Method::Get, ["v1", "connections"]) => out(200, connections::list(req, env).await?),
        (Method::Patch, ["v1", "connections", id]) => {
            out(200, connections::update(req, env, id).await?)
        }
        (Method::Delete, ["v1", "connections", id]) => {
            out(200, connections::disconnect(req, env, id).await?)
        }
        (Method::Post, ["internal", "cleanup"]) => {
            edge::require_internal(req, env)?;
            out(200, cleanup::run(env).await?)
        }
        (Method::Post, ["internal", "tokens", "lookup"]) => {
            out(200, token::lookup(req, env).await?)
        }
        (Method::Get, ["internal", "connections", id]) => {
            edge::require_internal(req, env)?;
            out(200, connections::internal_get(env, id).await?)
        }
        (Method::Get, ["health"]) => out(
            200,
            serde_json::json!({ "ok": true, "version": fnchain_shared_core::VERSION }),
        ),
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}
