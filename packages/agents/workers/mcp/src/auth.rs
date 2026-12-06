//! Who is calling `/mcp`: a Bearer API key, or an OAuth access token issued for
//! MCP apps. Both resolve to `KeyInfo` (account, key or connection id, mode).
//! The gateway checks the same credential again on every `invoke`.

use serde::Deserialize;
use snapfzz_identity_core::errors::INVALID_TOKEN;
use snapfzz_identity_core::{key_hash, key_mode, oauth};
use snapfzz_security_edge as security;
use snapfzz_shared_core::event::Mode;
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_edge::{self as edge, InternalCall};
use worker::{Env, Method, Request};

#[derive(Debug, Deserialize)]
pub struct KeyInfo {
    pub account_id: String,
    pub key_id: String,
    pub mode: Mode,
    pub revoked: bool,
}

pub struct Caller {
    /// The credential, forwarded unchanged to the gateway.
    pub token: String,
    pub info: KeyInfo,
}

/// Query parameters that must never carry a credential (agent-connect-oauth.md §4).
fn reject_query_credentials(req: &Request) -> Result<(), ApiError> {
    let Ok(url) = req.url() else { return Ok(()) };
    for (k, v) in url.query_pairs() {
        let k = k.to_ascii_lowercase();
        if matches!(
            k.as_str(),
            "api_key" | "apikey" | "key" | "token" | "access_token"
        ) || v.starts_with("snapfzz")
        {
            return Err(ApiError::invalid(
                "query",
                "Credentials are only accepted in the Authorization header, never in the URL.",
            ));
        }
    }
    Ok(())
}

fn invalid(is_token: bool) -> ApiError {
    if is_token {
        ApiError::of(&INVALID_TOKEN)
    } else {
        ApiError::of(&codes::INVALID_KEY)
    }
}

fn live(info: KeyInfo, is_token: bool) -> Result<KeyInfo, ApiError> {
    if info.revoked {
        Err(invalid(is_token))
    } else {
        Ok(info)
    }
}

pub async fn authenticate(req: &Request, env: &Env) -> Result<Caller, ApiError> {
    reject_query_credentials(req)?;
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::MISSING_KEY))?;
    let is_token = oauth::is_access_token(&token);
    if !is_token && key_mode(&token).is_none() {
        return Err(ApiError::of(&codes::INVALID_KEY));
    }
    let hash = key_hash(&edge::secret(env, "KEY_PEPPER")?, &token);
    let kv = env.kv("KEYS").map_err(edge::internal("kv binding KEYS"))?;
    let cached: Option<KeyInfo> = kv
        .get(&format!("key:{hash}"))
        .json()
        .await
        .map_err(edge::internal("kv get"))?;
    if let Some(info) = cached {
        let info = live(info, is_token)?;
        security::refuse_account(env, &info.account_id).await?;
        return Ok(Caller { token, info });
    }
    // Unknown credentials are all different, so a flood of random keys would
    // reach identity every time: the guard's key-miss limit bounds what one
    // address can cause (ADR-033).
    security::key_miss(req, env, security::Surface::Mcp).await?;
    let path = if is_token {
        "/internal/tokens/lookup"
    } else {
        "/internal/keys/lookup"
    };
    let reply = edge::call(
        env,
        InternalCall {
            binding: "AUTH",
            method: Method::Post,
            path: path.into(),
            body: Some(serde_json::json!({ "hash": hash })),
            headers: Vec::new(),
        },
    )
    .await?;
    if reply.status == 401 {
        return Err(invalid(is_token));
    }
    let info: KeyInfo =
        serde_json::from_value(reply.into_result()?).map_err(edge::internal("lookup reply"))?;
    let info = live(info, is_token)?;
    security::refuse_account(env, &info.account_id).await?;
    Ok(Caller { token, info })
}
