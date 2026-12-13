//! Connected apps (agent grants): list, set the daily limit, disconnect
//! (console-api.md §3.1), and the internal read billing uses for the limit.

use crate::db;
use crate::oauth::check_limit;
use crate::principal::{authorize_change, principal};
use crate::token::{cache_revoked, recache_grant};
use fnchain_identity_core::approvals::change;
use fnchain_identity_core::oauth as o;
use fnchain_shared_core::{ApiError, codes, time};
use fnchain_shared_edge as edge;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use worker::{Env, Request};

#[derive(Debug, Deserialize)]
struct GrantRow {
    id: String,
    account_id: String,
    client_id: String,
    client_name: String,
    scopes: String,
    daily_limit_usd_cents: Option<i64>,
    created_at: i64,
    last_used_at: Option<i64>,
    revoked_at: Option<i64>,
}

const COLS: &str = "id, account_id, client_id, client_name, scopes, daily_limit_usd_cents, created_at, last_used_at, revoked_at";

impl GrantRow {
    fn to_json(&self, spent_credits: i64) -> Value {
        json!({
            "id": self.id, "client_id": self.client_id, "client_name": self.client_name,
            "scopes": o::split_scopes(&self.scopes),
            "daily_limit_usd_cents": self.daily_limit_usd_cents,
            "spent_today_usd_cents": o::credits_to_usd_cents(spent_credits),
            "created_at": time::rfc3339(self.created_at),
            "last_used_at": self.last_used_at.map(time::rfc3339),
            "revoked_at": self.revoked_at.map(time::rfc3339),
        })
    }
}

/// Credits spent today (UTC) per connection, read from the usage aggregates.
/// Usage appears about a minute after a call; a missing table counts as zero.
async fn spent_today(env: &Env, account_id: &str) -> HashMap<String, i64> {
    #[derive(Deserialize)]
    struct S {
        key_id: String,
        credits: i64,
    }
    let now = edge::now_ms();
    let day_start = now - now.rem_euclid(86_400_000);
    let rows: Vec<S> = match db(env) {
        Ok(d) => edge::d1::all(
            &d,
            "SELECT key_id, SUM(credits) AS credits FROM usage_minute WHERE account_id = ?1 AND mode = 'live' AND minute >= ?2 AND key_id >= 'agt_' AND key_id < 'agt`' GROUP BY key_id",
            &[account_id.into(), day_start.into()],
        )
        .await
        .unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    rows.into_iter().map(|r| (r.key_id, r.credits)).collect()
}

async fn own(env: &Env, account_id: &str, id: &str) -> Result<GrantRow, ApiError> {
    let r: Option<GrantRow> = edge::d1::first(
        &db(env)?,
        &format!("SELECT {COLS} FROM agent_grant WHERE id = ?1 AND account_id = ?2"),
        &[id.into(), account_id.into()],
    )
    .await?;
    r.ok_or_else(|| ApiError::new(&codes::NOT_FOUND, "No such connection."))
}

pub async fn list(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let a = principal(req, env).await?.account;
    let rows: Vec<GrantRow> = edge::d1::all(
        &db(env)?,
        &format!("SELECT {COLS} FROM agent_grant WHERE account_id = ?1 ORDER BY created_at DESC"),
        &[(&a.id).into()],
    )
    .await?;
    let spent = spent_today(env, &a.id).await;
    let list: Vec<Value> = rows
        .iter()
        .map(|r| r.to_json(spent.get(&r.id).copied().unwrap_or(0)))
        .collect();
    Ok(json!({ "connections": list }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    #[serde(default)]
    daily_limit_usd_cents: Option<i64>,
}

pub async fn update(req: &mut Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let input: Patch = edge::read_small_json(req).await?;
    let limit = check_limit(input.daily_limit_usd_cents)?;
    let ch = change(
        "connections.update",
        &json!({ "id": id, "daily_limit_usd_cents": limit }),
    )?;
    let a = authorize_change(req, env, &ch).await?;
    let mut g = own(env, &a.id, id).await?;
    if g.revoked_at.is_some() {
        return Err(ApiError::new(
            &codes::CONFLICT,
            "This app is already disconnected.",
        ));
    }
    edge::d1::run(
        &db(env)?,
        "UPDATE agent_grant SET daily_limit_usd_cents = ?2 WHERE id = ?1",
        &[id.into(), limit.into()],
    )
    .await?;
    g.daily_limit_usd_cents = limit;
    recache_grant(env, id).await?;
    let spent = spent_today(env, &a.id).await;
    Ok(json!({ "connection": g.to_json(spent.get(id).copied().unwrap_or(0)) }))
}

/// End a grant: the grant and every token it ever issued (the whole family of
/// rotated pairs) stop working at once, and the gateway's cached entries are
/// rewritten as revoked. Used by disconnect, and when a used authorization code
/// or refresh token is presented again (L4).
pub async fn revoke_family(env: &Env, grant_id: &str, account_id: &str) -> Result<i64, ApiError> {
    let now = edge::now_ms();
    edge::d1::run(
        &db(env)?,
        "UPDATE agent_grant SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
        &[grant_id.into(), now.into()],
    )
    .await?;
    edge::d1::run(
        &db(env)?,
        "UPDATE oauth_token SET revoked_at = ?2 WHERE grant_id = ?1 AND revoked_at IS NULL",
        &[grant_id.into(), now.into()],
    )
    .await?;
    #[derive(Deserialize)]
    struct H {
        access_hash: String,
    }
    let live: Vec<H> = edge::d1::all(
        &db(env)?,
        "SELECT access_hash FROM oauth_token WHERE grant_id = ?1 AND access_expires_at > ?2",
        &[grant_id.into(), now.into()],
    )
    .await?;
    for h in live {
        cache_revoked(env, &h.access_hash, account_id, grant_id).await?;
    }
    Ok(now)
}

/// Disconnect: the grant and all its tokens stop working at once.
pub async fn disconnect(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let a = authorize_change(
        req,
        env,
        &change("connections.revoke", &json!({ "id": id }))?,
    )
    .await?;
    let mut g = own(env, &a.id, id).await?;
    if g.revoked_at.is_none() {
        g.revoked_at = Some(revoke_family(env, id, &g.account_id).await?);
    }
    let spent = spent_today(env, &a.id).await;
    Ok(json!({ "connection": g.to_json(spent.get(id).copied().unwrap_or(0)) }))
}

/// Internal: `GET /internal/connections/{id}`. Billing reads the daily limit
/// here to enforce it per call; `daily_limit_credits` is null for no limit.
pub async fn internal_get(env: &Env, id: &str) -> Result<Value, ApiError> {
    let g: Option<GrantRow> = edge::d1::first(
        &db(env)?,
        &format!("SELECT {COLS} FROM agent_grant WHERE id = ?1"),
        &[id.into()],
    )
    .await?;
    let g = g.ok_or_else(|| ApiError::new(&codes::NOT_FOUND, "No such connection."))?;
    Ok(json!({
        "id": g.id, "account_id": g.account_id, "client_id": g.client_id,
        "scopes": o::split_scopes(&g.scopes),
        "daily_limit_usd_cents": g.daily_limit_usd_cents,
        "daily_limit_credits": g.daily_limit_usd_cents.map(o::daily_limit_credits),
        "revoked": g.revoked_at.is_some(),
    }))
}
