//! Token endpoint (authorization code with PKCE, refresh with rotation),
//! revocation, and the gateway's lookup of OAuth access tokens.

use crate::db;
use crate::keys::{KeyInfo, cache};
use crate::oauth::{client, resource};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_identity_core::errors::{
    ACCESS_TOKEN_TTL_MS, INVALID_TOKEN, OAUTH_INVALID_GRANT, OAUTH_INVALID_REQUEST,
    OAUTH_UNSUPPORTED_GRANT_TYPE, REFRESH_TOKEN_TTL_MS,
};
use snapfzz_identity_core::oauth as o;
use snapfzz_identity_core::{key_hash, token_hash};
use snapfzz_shared_core::event::Mode;
use snapfzz_shared_core::{ApiError, ids};
use snapfzz_shared_edge as edge;
use std::collections::HashMap;
use worker::{Env, Request};

fn grant_err(m: &str) -> ApiError {
    ApiError::new(&OAUTH_INVALID_GRANT, m.to_string())
}

/// Parse a form body. A repeated parameter is `invalid_request` (RFC 6749 §3.2).
async fn form(req: &mut Request) -> Result<HashMap<String, String>, ApiError> {
    let bad = |m: &str| ApiError::new(&OAUTH_INVALID_REQUEST, m.to_string());
    let text = req
        .text()
        .await
        .map_err(|_| bad("Body could not be read."))?;
    if text.len() > 16 * 1024 {
        return Err(bad("Body is too large."));
    }
    let pairs = o::parse_form(&text).ok_or_else(|| bad("Body is not valid form data."))?;
    let mut m = HashMap::new();
    for (k, v) in pairs {
        if m.insert(k.clone(), v).is_some() {
            return Err(bad(&format!("Parameter `{k}` is repeated.")));
        }
    }
    Ok(m)
}

fn need<'a>(f: &'a HashMap<String, String>, k: &str) -> Result<&'a str, ApiError> {
    f.get(k)
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::new(&OAUTH_INVALID_REQUEST, format!("`{k}` is required.")))
}

fn pepper(env: &Env) -> Result<String, ApiError> {
    edge::secret(env, "KEY_PEPPER")
}

/// Issue an access and refresh pair for a grant.
async fn issue(env: &Env, grant_id: &str, scopes: &str) -> Result<Value, ApiError> {
    let access = o::new_access_token(&edge::random::<32>()?);
    let refresh = o::new_refresh_token(&edge::random::<32>()?);
    let now = edge::now_ms();
    edge::d1::run(
        &db(env)?,
        "INSERT INTO oauth_token (id, grant_id, access_hash, refresh_hash, scopes, access_expires_at, refresh_expires_at, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        &[
            (&ids::id("tok", &edge::random::<12>()?)).into(),
            grant_id.into(),
            (&key_hash(&pepper(env)?, &access)).into(),
            (&token_hash(&refresh)).into(),
            scopes.into(),
            (now + ACCESS_TOKEN_TTL_MS).into(),
            (now + REFRESH_TOKEN_TTL_MS).into(),
            now.into(),
        ],
    )
    .await?;
    Ok(json!({
        "access_token": access, "token_type": "Bearer", "expires_in": ACCESS_TOKEN_TTL_MS / 1000,
        "refresh_token": refresh, "scope": scopes,
    }))
}

#[derive(Deserialize)]
struct GrantState {
    client_id: String,
    revoked_at: Option<i64>,
    status: String,
}

async fn grant_state(env: &Env, grant_id: &str) -> Result<GrantState, ApiError> {
    let g: Option<GrantState> = edge::d1::first(
        &db(env)?,
        "SELECT g.client_id, g.revoked_at, a.status FROM agent_grant g JOIN account a ON a.id = g.account_id WHERE g.id = ?1",
        &[grant_id.into()],
    )
    .await?;
    let g = g.ok_or_else(|| grant_err("The connection no longer exists."))?;
    if g.revoked_at.is_some() || g.status != "active" {
        return Err(grant_err("The connection was removed."));
    }
    Ok(g)
}

/// `POST /oauth/token`
pub async fn token(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let f = form(req).await?;
    if let Some(r) = f.get("resource")
        && *r != resource(env)
    {
        return Err(ApiError::new(
            &OAUTH_INVALID_REQUEST,
            "Tokens are only issued for the Snapfzz MCP server.",
        ));
    }
    // Public clients only: the client must exist, but it holds no secret.
    client(env, need(&f, "client_id")?).await?;
    match need(&f, "grant_type")? {
        "authorization_code" => exchange_code(env, &f).await,
        "refresh_token" => refresh(env, &f).await,
        _ => Err(ApiError::of(&OAUTH_UNSUPPORTED_GRANT_TYPE)),
    }
}

#[derive(Deserialize)]
struct CodeRow {
    grant_id: String,
    client_id: String,
    redirect_uri: String,
    scopes: String,
    code_challenge: String,
    expires_at: i64,
    used_at: Option<i64>,
}

async fn exchange_code(env: &Env, f: &HashMap<String, String>) -> Result<Value, ApiError> {
    let code = need(f, "code")?;
    let verifier = need(f, "code_verifier")?;
    let hash = token_hash(code);
    let now = edge::now_ms();
    let row: Option<CodeRow> = edge::d1::first(
        &db(env)?,
        "SELECT grant_id, client_id, redirect_uri, scopes, code_challenge, expires_at, used_at FROM oauth_code WHERE hash = ?1",
        &[(&hash).into()],
    )
    .await?;
    let row = row.ok_or_else(|| grant_err("The code is not valid."))?;
    if row.used_at.is_some() || row.expires_at <= now {
        return Err(grant_err("The code expired or was already used."));
    }
    // Single use: only the request that flips used_at wins.
    let changed = edge::d1::run(
        &db(env)?,
        "UPDATE oauth_code SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL",
        &[(&hash).into(), now.into()],
    )
    .await?;
    if changed != 1 {
        return Err(grant_err("The code expired or was already used."));
    }
    if row.client_id != need(f, "client_id")? {
        return Err(grant_err("The code was issued to another app."));
    }
    if row.redirect_uri != need(f, "redirect_uri")? {
        return Err(grant_err(
            "redirect_uri does not match the authorization request.",
        ));
    }
    if !o::verify_pkce(&row.code_challenge, verifier) {
        return Err(grant_err("code_verifier does not match the challenge."));
    }
    grant_state(env, &row.grant_id).await?;
    issue(env, &row.grant_id, &row.scopes).await
}

#[derive(Deserialize)]
struct RefreshRow {
    id: String,
    grant_id: String,
    scopes: String,
    refresh_expires_at: i64,
    rotated_at: Option<i64>,
    revoked_at: Option<i64>,
}

async fn refresh(env: &Env, f: &HashMap<String, String>) -> Result<Value, ApiError> {
    let now = edge::now_ms();
    let hash = token_hash(need(f, "refresh_token")?);
    let row: Option<RefreshRow> = edge::d1::first(
        &db(env)?,
        "SELECT id, grant_id, scopes, refresh_expires_at, rotated_at, revoked_at FROM oauth_token WHERE refresh_hash = ?1",
        &[(&hash).into()],
    )
    .await?;
    let row = row.ok_or_else(|| grant_err("The refresh token is not valid."))?;
    if row.rotated_at.is_some() || row.revoked_at.is_some() || row.refresh_expires_at <= now {
        return Err(grant_err(
            "The refresh token expired, was used or was revoked.",
        ));
    }
    let g = grant_state(env, &row.grant_id).await?;
    if g.client_id != need(f, "client_id")? {
        return Err(grant_err("The refresh token was issued to another app."));
    }
    // A refresh may narrow the scopes, never widen them.
    let scopes = match f.get("scope").filter(|s| !s.is_empty()) {
        Some(s) => {
            let want = o::parse_scopes(s)?;
            let have = o::split_scopes(&row.scopes);
            if want.iter().any(|w| !have.iter().any(|h| h == w)) {
                return Err(ApiError::of(
                    &snapfzz_identity_core::errors::OAUTH_INVALID_SCOPE,
                ));
            }
            want.join(" ")
        }
        None => row.scopes.clone(),
    };
    let changed = edge::d1::run(
        &db(env)?,
        "UPDATE oauth_token SET rotated_at = ?2 WHERE id = ?1 AND rotated_at IS NULL",
        &[(&row.id).into(), now.into()],
    )
    .await?;
    if changed != 1 {
        return Err(grant_err("The refresh token was already used."));
    }
    issue(env, &row.grant_id, &scopes).await
}

#[derive(Deserialize)]
struct TokRow {
    id: String,
    access_hash: String,
    grant_id: String,
    account_id: String,
}

/// `POST /oauth/revoke` (RFC 7009). Unknown tokens are fine: the answer is the same.
pub async fn revoke(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let f = form(req).await?;
    let t = need(&f, "token")?;
    let hash = if o::is_access_token(t) {
        key_hash(&pepper(env)?, t)
    } else {
        token_hash(t)
    };
    let row: Option<TokRow> = edge::d1::first(
        &db(env)?,
        "SELECT t.id, t.access_hash, t.grant_id, g.account_id FROM oauth_token t JOIN agent_grant g ON g.id = t.grant_id \
         WHERE t.access_hash = ?1 OR t.refresh_hash = ?1",
        &[(&hash).into()],
    )
    .await?;
    if let Some(r) = row {
        edge::d1::run(
            &db(env)?,
            "UPDATE oauth_token SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
            &[(&r.id).into(), edge::now_ms().into()],
        )
        .await?;
        cache_revoked(env, &r.access_hash, &r.account_id, &r.grant_id).await?;
    }
    Ok(json!({}))
}

/// Mark an access token dead in the gateway's KV cache at once.
pub async fn cache_revoked(
    env: &Env,
    access_hash: &str,
    account_id: &str,
    grant_id: &str,
) -> Result<(), ApiError> {
    let info = KeyInfo {
        account_id: account_id.into(),
        key_id: grant_id.into(),
        mode: Mode::Live,
        revoked: true,
    };
    cache(env, access_hash, &info, 300).await
}

#[derive(Deserialize)]
struct LookupInput {
    hash: String,
}

#[derive(Deserialize)]
struct LookupRow {
    access_expires_at: i64,
    revoked_at: Option<i64>,
    grant_id: String,
    account_id: String,
    grant_revoked_at: Option<i64>,
    status: String,
}

/// Internal: `POST /internal/tokens/lookup {hash}` with `hash = key_hash(KEY_PEPPER, token)`.
/// Answers like `/internal/keys/lookup`: `{account_id, key_id, mode, revoked}`,
/// where `key_id` is the connection (agent grant) id. Unknown and expired
/// tokens are `identity.invalid_token`.
pub async fn lookup(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: LookupInput = edge::read_json(req).await?;
    let row: Option<LookupRow> = edge::d1::first(
        &db(env)?,
        "SELECT t.access_expires_at, t.revoked_at, g.id AS grant_id, g.account_id, g.revoked_at AS grant_revoked_at, a.status \
         FROM oauth_token t JOIN agent_grant g ON g.id = t.grant_id JOIN account a ON a.id = g.account_id \
         WHERE t.access_hash = ?1",
        &[(&input.hash).into()],
    )
    .await?;
    let row = row.ok_or_else(|| ApiError::of(&INVALID_TOKEN))?;
    let now = edge::now_ms();
    if row.access_expires_at <= now {
        return Err(ApiError::new(
            &INVALID_TOKEN,
            "Access token expired. Refresh it.",
        ));
    }
    let info = KeyInfo {
        account_id: row.account_id,
        key_id: row.grant_id.clone(),
        mode: Mode::Live,
        revoked: row.revoked_at.is_some()
            || row.grant_revoked_at.is_some()
            || row.status != "active",
    };
    // KV keeps entries at least 60 s; never cache past the token's own expiry.
    let remaining_s = ((row.access_expires_at - now) / 1000).max(0) as u64;
    if info.revoked || remaining_s >= 60 {
        cache(env, &input.hash, &info, remaining_s.clamp(60, 300)).await?;
    }
    if !info.revoked {
        edge::d1::run(
            &db(env)?,
            "UPDATE agent_grant SET last_used_at = ?2 WHERE id = ?1",
            &[(&row.grant_id).into(), now.into()],
        )
        .await?;
    }
    serde_json::to_value(&info).map_err(edge::internal("json"))
}
