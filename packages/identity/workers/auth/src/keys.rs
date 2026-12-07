//! API keys: create, list, roll, revoke, and the gateway's lookup by hash.
//! The gateway caches lookups in KV `KEYS` (`key:<hash>`); revoking writes the
//! cache entry at once.

use crate::db;
use crate::principal::{authorize_change, principal};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use snapfzz_identity_core::approvals::change;
use snapfzz_identity_core::errors::{MAX_ACTIVE_KEYS, TOO_MANY_KEYS};
use snapfzz_identity_core::{key_hash, key_prefix, new_key};
use snapfzz_shared_core::event::Mode;
use snapfzz_shared_core::{ApiError, codes, ids, time};
use snapfzz_shared_edge as edge;
use worker::{Env, Request};

/// KV cache lifetime for a key lookup (DEC-040). A revoke overwrites the entry
/// with a tombstone at once; in other locations a stale entry can last up to
/// this long. 300 s keeps KV writes inside the Workers Free daily limit.
pub const KEY_CACHE_TTL_S: u64 = 300;

/// A revoked key is written over its cache entry, and stays for longer than
/// any live entry could, so a stale "valid" entry cannot outlast it.
pub const TOMBSTONE_TTL_S: u64 = 600;

#[derive(Debug, Deserialize)]
struct KeyRow {
    id: String,
    account_id: String,
    name: String,
    prefix: String,
    mode: String,
    created_at: i64,
    last_used_at: Option<i64>,
    revoked_at: Option<i64>,
}

impl KeyRow {
    fn to_json(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "prefix": self.prefix, "mode": self.mode,
            "created_at": time::rfc3339(self.created_at),
            "last_used_at": self.last_used_at.map(time::rfc3339),
            "revoked_at": self.revoked_at.map(time::rfc3339),
        })
    }
}

/// What the gateway caches per key hash.
#[derive(Debug, Serialize, Deserialize)]
pub struct KeyInfo {
    pub account_id: String,
    pub key_id: String,
    pub mode: Mode,
    pub revoked: bool,
    /// OAuth connections only: the granted scopes. API keys carry none (all scopes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<Vec<String>>,
    /// OAuth connections only: the daily limit in credits, if the person set one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_limit_credits: Option<i64>,
}

impl KeyInfo {
    pub fn key(account_id: String, key_id: String, mode: Mode, revoked: bool) -> Self {
        KeyInfo {
            account_id,
            key_id,
            mode,
            revoked,
            scopes: None,
            daily_limit_credits: None,
        }
    }
}

const COLS: &str = "id, account_id, name, prefix, mode, created_at, last_used_at, revoked_at";

pub async fn cache(env: &Env, hash: &str, info: &KeyInfo, ttl_s: u64) -> Result<(), ApiError> {
    let kv = env.kv("KEYS").map_err(edge::internal("kv binding KEYS"))?;
    let v = serde_json::to_string(info).map_err(edge::internal("json"))?;
    kv.put(&format!("key:{hash}"), v)
        .map_err(edge::internal("kv put"))?
        .expiration_ttl(ttl_s)
        .execute()
        .await
        .map_err(edge::internal("kv put"))
}

fn pepper(env: &Env) -> Result<String, ApiError> {
    edge::secret(env, "KEY_PEPPER")
}

pub async fn list(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let a = principal(req, env).await?.account;
    let rows: Vec<KeyRow> = edge::d1::all(
        &db(env)?,
        &format!("SELECT {COLS} FROM api_key WHERE account_id = ?1 ORDER BY created_at DESC"),
        &[(&a.id).into()],
    )
    .await?;
    Ok(json!({ "keys": rows.iter().map(KeyRow::to_json).collect::<Vec<_>>() }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateInput {
    name: String,
    mode: String,
}

async fn insert_key(
    env: &Env,
    account_id: &str,
    name: &str,
    mode: Mode,
) -> Result<(KeyRow, String), ApiError> {
    let secret = new_key(mode, &edge::random::<32>()?);
    let id = ids::id("key", &edge::random::<12>()?);
    let now = edge::now_ms();
    edge::d1::run(
        &db(env)?,
        "INSERT INTO api_key (id, account_id, name, prefix, hash, mode, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            (&id).into(),
            account_id.into(),
            name.into(),
            (&key_prefix(&secret)).into(),
            (&key_hash(&pepper(env)?, &secret)).into(),
            mode.as_str().into(),
            now.into(),
        ],
    )
    .await?;
    let row = KeyRow {
        id,
        account_id: account_id.into(),
        name: name.into(),
        prefix: key_prefix(&secret),
        mode: mode.as_str().into(),
        created_at: now,
        last_used_at: None,
        revoked_at: None,
    };
    Ok((row, secret))
}

pub async fn create(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: CreateInput = edge::read_small_json(req).await?;
    let ch = change(
        "keys.create",
        &json!({ "name": input.name, "mode": input.mode }),
    )?;
    let a = authorize_change(req, env, &ch).await?;
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ApiError::invalid(
            "name",
            "Name must be 1 to 60 characters.",
        ));
    }
    let mode = Mode::parse(&input.mode)
        .ok_or_else(|| ApiError::invalid("mode", "Mode must be live or test."))?;
    // Test keys spend the free monthly test credits: one mailbox, no disposable address (DEC-072).
    if mode == Mode::Test
        && let Some(b) = crate::free_grants::block(&db(env)?, &a).await?
    {
        return Err(crate::free_grants::refusal(b));
    }
    #[derive(Deserialize)]
    struct Count {
        n: i64,
    }
    let active: Option<Count> = edge::d1::first(
        &db(env)?,
        "SELECT COUNT(*) AS n FROM api_key WHERE account_id = ?1 AND revoked_at IS NULL",
        &[(&a.id).into()],
    )
    .await?;
    if active.map_or(0, |c| c.n) >= MAX_ACTIVE_KEYS {
        return Err(ApiError::of(&TOO_MANY_KEYS));
    }
    let (row, secret) = insert_key(env, &a.id, name, mode).await?;
    Ok(json!({ "key": row.to_json(), "secret": secret }))
}

async fn own_key(env: &Env, account_id: &str, id: &str) -> Result<KeyRow, ApiError> {
    let row: Option<KeyRow> = edge::d1::first(
        &db(env)?,
        &format!("SELECT {COLS} FROM api_key WHERE id = ?1 AND account_id = ?2"),
        &[id.into(), account_id.into()],
    )
    .await?;
    row.ok_or_else(|| ApiError::new(&codes::NOT_FOUND, "No such key."))
}

async fn revoke_row(env: &Env, row: &KeyRow) -> Result<i64, ApiError> {
    let now = edge::now_ms();
    #[derive(Deserialize)]
    struct H {
        hash: String,
    }
    let h: Option<H> = edge::d1::first(
        &db(env)?,
        "SELECT hash FROM api_key WHERE id = ?1",
        &[(&row.id).into()],
    )
    .await?;
    edge::d1::run(
        &db(env)?,
        "UPDATE api_key SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
        &[(&row.id).into(), now.into()],
    )
    .await?;
    if let Some(h) = h {
        let mode = Mode::parse(&row.mode).unwrap_or(Mode::Live);
        cache(
            env,
            &h.hash,
            &KeyInfo::key(row.account_id.clone(), row.id.clone(), mode, true),
            TOMBSTONE_TTL_S,
        )
        .await?;
    }
    Ok(now)
}

pub async fn roll(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let a = authorize_change(req, env, &change("keys.roll", &json!({ "id": id }))?).await?;
    let old = own_key(env, &a.id, id).await?;
    if old.revoked_at.is_some() {
        return Err(ApiError::new(
            &codes::CONFLICT,
            "This key is already revoked.",
        ));
    }
    revoke_row(env, &old).await?;
    let mode = Mode::parse(&old.mode).unwrap_or(Mode::Live);
    let (row, secret) = insert_key(env, &a.id, &old.name, mode).await?;
    Ok(json!({ "key": row.to_json(), "secret": secret }))
}

pub async fn revoke(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let a = authorize_change(req, env, &change("keys.revoke", &json!({ "id": id }))?).await?;
    let mut row = own_key(env, &a.id, id).await?;
    if row.revoked_at.is_none() {
        row.revoked_at = Some(revoke_row(env, &row).await?);
    }
    Ok(json!({ "key": row.to_json() }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookupInput {
    hash: String,
}

/// Internal: gateway cache miss. Returns the key's account and mode, caches it,
/// and records when the key was last seen (at most once per cache period).
pub async fn lookup(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: LookupInput = edge::read_internal_json(req, env, edge::MAX_SMALL_BODY).await?;
    #[derive(Deserialize)]
    struct Row {
        id: String,
        account_id: String,
        mode: String,
        revoked_at: Option<i64>,
        status: String,
    }
    let row: Option<Row> = edge::d1::first(
        &db(env)?,
        "SELECT k.id, k.account_id, k.mode, k.revoked_at, a.status FROM api_key k JOIN account a ON a.id = k.account_id WHERE k.hash = ?1",
        &[(&input.hash).into()],
    )
    .await?;
    let row = row.ok_or_else(|| ApiError::of(&codes::INVALID_KEY))?;
    let info = KeyInfo::key(
        row.account_id,
        row.id.clone(),
        Mode::parse(&row.mode).unwrap_or(Mode::Live),
        row.revoked_at.is_some() || row.status != "active",
    );
    cache(env, &input.hash, &info, KEY_CACHE_TTL_S).await?;
    if !info.revoked {
        edge::d1::run(
            &db(env)?,
            "UPDATE api_key SET last_used_at = ?2 WHERE id = ?1",
            &[(&row.id).into(), edge::now_ms().into()],
        )
        .await?;
    }
    serde_json::to_value(&info).map_err(edge::internal("json"))
}
