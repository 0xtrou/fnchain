//! Token endpoint (authorization code with PKCE, refresh with rotation),
//! revocation, and the gateway's lookup of OAuth access tokens.

use crate::connections::revoke_family;
use crate::db;
use crate::keys::{KEY_CACHE_TTL_S, KeyInfo, TOMBSTONE_TTL_S, cache};
use crate::oauth::{known_client, resource};
use fnchain_identity_core::errors::{
    ACCESS_TOKEN_TTL_MS, INVALID_TOKEN, OAUTH_INVALID_GRANT, OAUTH_INVALID_REQUEST,
    OAUTH_UNSUPPORTED_GRANT_TYPE, REFRESH_TOKEN_TTL_MS,
};
use fnchain_identity_core::oauth as o;
use fnchain_identity_core::{key_hash, token_hash};
use fnchain_shared_core::event::Mode;
use fnchain_shared_core::{ApiError, ids};
use fnchain_shared_edge as edge;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use worker::{Env, Request};

pub(crate) fn grant_err(m: &str) -> ApiError {
    ApiError::new(&OAUTH_INVALID_GRANT, m.to_string())
}

/// Parse a form body. A repeated parameter is `invalid_request` (RFC 6749 §3.2).
pub(crate) async fn form(req: &mut Request) -> Result<HashMap<String, String>, ApiError> {
    let bad = |m: &str| ApiError::new(&OAUTH_INVALID_REQUEST, m.to_string());
    let bytes = edge::read_body(req, 16 * 1024)
        .await
        .map_err(|e| match e.code() {
            "body_too_large" => bad("Body is too large."),
            _ => bad("Body could not be read."),
        })?;
    let text = String::from_utf8(bytes).map_err(|_| bad("Body is not valid UTF-8."))?;
    let pairs = o::parse_form(&text).ok_or_else(|| bad("Body is not valid form data."))?;
    let mut m = HashMap::new();
    for (k, v) in pairs {
        if m.insert(k.clone(), v).is_some() {
            return Err(bad(&format!("Parameter `{k}` is repeated.")));
        }
    }
    Ok(m)
}

pub(crate) fn need<'a>(f: &'a HashMap<String, String>, k: &str) -> Result<&'a str, ApiError> {
    f.get(k)
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::new(&OAUTH_INVALID_REQUEST, format!("`{k}` is required.")))
}

fn pepper(env: &Env) -> Result<String, ApiError> {
    edge::secret(env, "KEY_PEPPER")
}

/// Issue an access and refresh pair for a grant.
pub(crate) async fn issue(env: &Env, grant_id: &str, scopes: &str) -> Result<Value, ApiError> {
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
pub(crate) struct GrantState {
    client_id: String,
    pub(crate) scopes: String,
    revoked_at: Option<i64>,
    status: String,
}

pub(crate) async fn grant_state(env: &Env, grant_id: &str) -> Result<GrantState, ApiError> {
    let g: Option<GrantState> = edge::d1::first(
        &db(env)?,
        "SELECT g.client_id, g.scopes, g.revoked_at, a.status FROM agent_grant g JOIN account a ON a.id = g.account_id WHERE g.id = ?1",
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
            "Tokens are only issued for the Fnchain MCP server.",
        ));
    }
    // Public clients only: the client must exist, but it holds no secret. This
    // endpoint has no sign-in, so it only looks up clients it already knows;
    // it never fetches a client metadata document (M3).
    known_client(env, need(&f, "client_id")?).await?;
    match need(&f, "grant_type")? {
        "authorization_code" => exchange_code(env, &f).await,
        "refresh_token" => refresh(env, &f).await,
        fnchain_identity_core::device::GRANT_TYPE => crate::device::exchange(env, &f).await,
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
    // Everything the request must prove is checked first. A stranger holding a
    // stolen code, without its verifier, then cannot use it up (which would
    // lock the real app out) and cannot trigger the replay revocation below.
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
    if row.expires_at <= now {
        return Err(grant_err("The code expired or was already used."));
    }
    // Single use: only the request that flips used_at wins. A code that was
    // already used and is presented again with a correct verifier is a replay
    // (RFC 6749 §4.1.2): what it issued is revoked.
    let changed = if row.used_at.is_some() {
        0
    } else {
        edge::d1::run(
            &db(env)?,
            "UPDATE oauth_code SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL",
            &[(&hash).into(), now.into()],
        )
        .await?
    };
    if changed != 1 {
        revoke_replayed(env, &row.grant_id, "code").await?;
        return Err(grant_err("The code expired or was already used."));
    }
    let g = grant_state(env, &row.grant_id).await?;
    issue(
        env,
        &row.grant_id,
        &o::intersect_scopes(&row.scopes, &g.scopes).join(" "),
    )
    .await
}

/// A code or refresh token that was already spent came back: end the grant and
/// all its tokens, and say so in the log (no token, only the ids).
async fn revoke_replayed(env: &Env, grant_id: &str, what: &str) -> Result<(), ApiError> {
    #[derive(Deserialize)]
    struct G {
        account_id: String,
        revoked_at: Option<i64>,
    }
    let g: Option<G> = edge::d1::first(
        &db(env)?,
        "SELECT account_id, revoked_at FROM agent_grant WHERE id = ?1",
        &[grant_id.into()],
    )
    .await?;
    let Some(g) = g.filter(|g| g.revoked_at.is_none()) else {
        return Ok(());
    };
    revoke_family(env, grant_id, &g.account_id).await?;
    edge::log(
        crate::DOMAIN,
        "oauth_reuse_revoked",
        json!({ "grant_id": grant_id, "account_id": g.account_id, "what": what }),
    );
    Ok(())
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
    if row.revoked_at.is_some() || row.refresh_expires_at <= now {
        return Err(grant_err(
            "The refresh token expired, was used or was revoked.",
        ));
    }
    // The client is checked first, so only the app the token was issued to can
    // cause a revocation.
    let g = grant_state(env, &row.grant_id).await?;
    if g.client_id != need(f, "client_id")? {
        return Err(grant_err("The refresh token was issued to another app."));
    }
    if let Some(at) = row.rotated_at {
        // A rotated refresh token is spent. Presented again later, it was copied:
        // the whole family is revoked. Within a few seconds it is more likely a
        // retry after a lost response, which is only refused.
        if o::is_reuse(at, now) {
            revoke_replayed(env, &row.grant_id, "refresh").await?;
        }
        return Err(grant_err(
            "The refresh token expired, was used or was revoked.",
        ));
    }
    // A refresh may narrow the scopes, never widen them. What the token holds is
    // also cut to what the connection holds now: if the person narrowed the
    // connection since, an older token does not keep the wider scopes.
    let held = o::intersect_scopes(&row.scopes, &g.scopes).join(" ");
    let scopes = match f.get("scope").filter(|s| !s.is_empty()) {
        Some(s) => {
            let want = o::parse_scopes(s)?;
            let have = o::split_scopes(&held);
            if want.iter().any(|w| !have.iter().any(|h| h == w)) {
                return Err(ApiError::of(
                    &fnchain_identity_core::errors::OAUTH_INVALID_SCOPE,
                ));
            }
            want.join(" ")
        }
        None => held,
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
        // Empty scopes, not `None`: the entry is final, not a stale one to refresh.
        scopes: Some(Vec::new()),
        daily_limit_credits: None,
    };
    cache(env, access_hash, &info, TOMBSTONE_TTL_S).await
}

/// The limit in credits for a stored daily limit in USD cents.
fn limit_credits(usd_cents: Option<i64>) -> Option<i64> {
    usd_cents.map(o::daily_limit_credits)
}

/// Rewrite the gateway's cached entries for a grant's live access tokens, so a
/// changed daily limit applies at once instead of after the cache lifetime.
pub async fn recache_grant(env: &Env, grant_id: &str) -> Result<(), ApiError> {
    #[derive(Deserialize)]
    struct Live {
        access_hash: String,
        scopes: String,
        grant_scopes: String,
        access_expires_at: i64,
        account_id: String,
        daily_limit_usd_cents: Option<i64>,
    }
    let now = edge::now_ms();
    let rows: Vec<Live> = edge::d1::all(
        &db(env)?,
        "SELECT t.access_hash, t.scopes, g.scopes AS grant_scopes, t.access_expires_at, g.account_id, g.daily_limit_usd_cents \
         FROM oauth_token t JOIN agent_grant g ON g.id = t.grant_id \
         WHERE t.grant_id = ?1 AND t.revoked_at IS NULL AND g.revoked_at IS NULL AND t.access_expires_at > ?2",
        &[grant_id.into(), now.into()],
    )
    .await?;
    for r in rows {
        let ttl = (((r.access_expires_at - now) / 1000).max(0) as u64).min(KEY_CACHE_TTL_S);
        if ttl < 60 {
            continue;
        }
        let info = KeyInfo {
            account_id: r.account_id,
            key_id: grant_id.into(),
            mode: Mode::Live,
            revoked: false,
            scopes: Some(o::intersect_scopes(&r.scopes, &r.grant_scopes)),
            daily_limit_credits: limit_credits(r.daily_limit_usd_cents),
        };
        cache(env, &r.access_hash, &info, ttl).await?;
    }
    Ok(())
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
    scopes: String,
    grant_scopes: String,
    daily_limit_usd_cents: Option<i64>,
}

/// Internal: `POST /internal/tokens/lookup {hash}` with `hash = key_hash(KEY_PEPPER, token)`.
/// Answers like `/internal/keys/lookup`: `{account_id, key_id, mode, revoked}`,
/// where `key_id` is the connection (agent grant) id. Unknown and expired
/// tokens are `identity.invalid_token`.
pub async fn lookup(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: LookupInput = edge::read_internal_json(req, env, edge::MAX_SMALL_BODY).await?;
    let row: Option<LookupRow> = edge::d1::first(
        &db(env)?,
        "SELECT t.access_expires_at, t.revoked_at, g.id AS grant_id, g.account_id, g.revoked_at AS grant_revoked_at, a.status, \
         t.scopes, g.scopes AS grant_scopes, g.daily_limit_usd_cents \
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
        scopes: Some(o::intersect_scopes(&row.scopes, &row.grant_scopes)),
        daily_limit_credits: limit_credits(row.daily_limit_usd_cents),
    };
    // KV keeps entries at least 60 s; never cache past the token's own expiry.
    let remaining_s = ((row.access_expires_at - now) / 1000).max(0) as u64;
    if info.revoked || remaining_s >= 60 {
        cache(
            env,
            &input.hash,
            &info,
            remaining_s.clamp(60, KEY_CACHE_TTL_S),
        )
        .await?;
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
