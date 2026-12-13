//! Owner endpoints (ADR-033), called by the Odoo admin with
//! `Authorization: Bearer <FNCHAIN_ADMIN_TOKEN>` through the gateway's
//! `/v1/admin/security/*`. Fail closed: without the secret every call is
//! refused.

use fnchain_security_core::DOMAIN;
use fnchain_security_core::bans::{
    self, BanKind, BanRow, EventFilter, NewBan, SettingsUpdate, check_new, cursor_of, page_limit,
    parse_cursor,
};
use fnchain_security_core::errors::{ADMIN_UNAUTHORIZED, BAN_NOT_FOUND};
use fnchain_security_core::snapshot::{KV_KEY, Settings};
use fnchain_shared_core::{ApiError, ids};
use fnchain_shared_edge::d1::{self, P};
use fnchain_shared_edge::{self as edge};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{Env, Request};

use crate::db;

const BAN_COLS: &str = "id, kind, value, note, created_by, created_at";
const EVENT_COLS: &str = "id, created_at, surface, kind, signature_id, signature_label, ip, fp, browser_like, ban_candidate, cross_site, status, method, path, network, components, headers";

/// A constant-time check of the admin token.
pub fn require_admin(req: &Request, env: &Env) -> Result<(), ApiError> {
    let expected =
        edge::secret(env, "FNCHAIN_ADMIN_TOKEN").map_err(|_| ApiError::of(&ADMIN_UNAUTHORIZED))?;
    let given = edge::bearer(req).unwrap_or_default();
    let same = !expected.is_empty()
        && given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0;
    if same {
        Ok(())
    } else {
        Err(ApiError::of(&ADMIN_UNAUTHORIZED))
    }
}

fn query(req: &Request, name: &str) -> Option<String> {
    req.url()
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
        .filter(|v| !v.is_empty())
}

#[derive(Deserialize)]
struct SettingsRow {
    hard_ban: i64,
    auto_watch: i64,
    updated_by: Option<String>,
    updated_at: i64,
}

pub async fn settings(env: &Env) -> Result<(Settings, Option<String>, i64), ApiError> {
    let row: Option<SettingsRow> = d1::first(
        &db(env)?,
        "SELECT hard_ban, auto_watch, updated_by, updated_at FROM security_settings WHERE id = 1",
        &[],
    )
    .await?;
    Ok(row.map_or((Settings::default(), None, 0), |r| {
        (
            Settings {
                hard_ban: r.hard_ban == 1,
                auto_watch: r.auto_watch == 1,
            },
            r.updated_by,
            r.updated_at,
        )
    }))
}

pub fn settings_json((s, by, at): &(Settings, Option<String>, i64)) -> Value {
    json!({ "hard_ban": s.hard_ban, "auto_watch": s.auto_watch, "updated_by": by, "updated_at": at })
}

#[derive(Deserialize)]
struct KindValue {
    kind: String,
    value: String,
}

/// Rebuild the snapshot from D1 and write it to KV. Called after every change;
/// edge isolates pick it up within the KV and isolate cache times.
pub async fn publish_snapshot(env: &Env) -> Result<Value, ApiError> {
    let rows: Vec<KindValue> = d1::all(
        &db(env)?,
        "SELECT kind, value FROM security_bans ORDER BY kind, value",
        &[],
    )
    .await?;
    let (s, _, _) = settings(env).await?;
    let pairs: Vec<(String, String)> = rows.into_iter().map(|r| (r.kind, r.value)).collect();
    let list = bans::build_snapshot(&pairs, s, edge::now_ms());
    let text = serde_json::to_string(&list).map_err(edge::internal("snapshot json"))?;
    let kv = env.kv("KEYS").map_err(edge::internal("kv binding KEYS"))?;
    kv.put(KV_KEY, text)
        .map_err(edge::internal("kv put"))?
        .execute()
        .await
        .map_err(edge::internal("kv put"))?;
    let counts = json!({ "ips": list.ips.len(), "fps": list.fps.len(), "emails": list.emails.len(),
        "email_domains": list.email_domains.len(), "accounts": list.accounts.len() });
    edge::log(DOMAIN, "snapshot_published", counts.clone());
    Ok(json!({ "built_at": list.built_at, "counts": counts, "settings": list.settings }))
}

/// `GET /v1/admin/security/bans?kind=&cursor=&limit=`: oldest first.
pub async fn list_bans(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let limit = page_limit(query(req, "limit").as_deref());
    let (t, id) = parse_cursor(query(req, "cursor").as_deref())?;
    let db = db(env)?;
    let rows: Vec<BanRow> = match query(req, "kind") {
        Some(k) => {
            let kind =
                BanKind::parse(&k).ok_or_else(|| ApiError::invalid("kind", "Unknown kind."))?;
            d1::all(
                &db,
                &format!(
                    "SELECT {BAN_COLS} FROM security_bans WHERE kind = ?1 AND (created_at, id) > (?2, ?3) \
                     ORDER BY created_at, id LIMIT ?4"
                ),
                &[kind.as_str().into(), t.into(), (&id).into(), limit.into()],
            )
            .await?
        }
        None => {
            d1::all(
                &db,
                &format!(
                    "SELECT {BAN_COLS} FROM security_bans WHERE (created_at, id) > (?1, ?2) \
                     ORDER BY created_at, id LIMIT ?3"
                ),
                &[t.into(), (&id).into(), limit.into()],
            )
            .await?
        }
    };
    let next = (rows.len() as i64 == limit)
        .then(|| rows.last().map(|r| cursor_of(r.created_at, &r.id)))
        .flatten();
    Ok(json!({ "bans": rows.iter().map(BanRow::to_json).collect::<Vec<_>>(), "next_cursor": next }))
}

/// `POST /v1/admin/security/bans {kind, value, note?, created_by}`. Adding a
/// ban that exists answers the existing one (200); a new one answers 201.
pub async fn add_ban(req: &mut Request, env: &Env) -> Result<(u16, Value), ApiError> {
    let body: NewBan = edge::read_small_json(req).await?;
    let (kind, value, note, by) = check_new(&body)?;
    let db = db(env)?;
    let id = ids::id("ban", &edge::random::<16>()?);
    let changed = d1::run(
        &db,
        "INSERT INTO security_bans (id, kind, value, note, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(kind, value) DO NOTHING",
        &[
            (&id).into(),
            kind.as_str().into(),
            (&value).into(),
            note.as_deref().into(),
            (&by).into(),
            edge::now_ms().into(),
        ],
    )
    .await?;
    let row: Option<BanRow> = d1::first(
        &db,
        &format!("SELECT {BAN_COLS} FROM security_bans WHERE kind = ?1 AND value = ?2"),
        &[kind.as_str().into(), (&value).into()],
    )
    .await?;
    let row = row.ok_or_else(|| ApiError::internal("ban not readable after insert"))?;
    if changed == 1 {
        edge::log(
            DOMAIN,
            "ban_added",
            json!({ "ban_id": row.id, "kind": row.kind, "created_by": row.created_by }),
        );
    }
    let snapshot = publish_snapshot(env).await?;
    let status = if changed == 1 { 201 } else { 200 };
    Ok((
        status,
        json!({ "ban": row.to_json(), "snapshot": snapshot }),
    ))
}

/// `DELETE /v1/admin/security/bans/{id}?removed_by=`.
pub async fn remove_ban(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let changed = d1::run(
        &db(env)?,
        "DELETE FROM security_bans WHERE id = ?1",
        &[id.into()],
    )
    .await?;
    if changed == 0 {
        return Err(ApiError::of(&BAN_NOT_FOUND));
    }
    let by: String = query(req, "removed_by")
        .unwrap_or_default()
        .chars()
        .take(100)
        .collect();
    edge::log(
        DOMAIN,
        "ban_removed",
        json!({ "ban_id": id, "removed_by": by }),
    );
    let snapshot = publish_snapshot(env).await?;
    Ok(json!({ "removed": id, "snapshot": snapshot }))
}

/// `PUT /v1/admin/security/settings {hard_ban?, auto_watch?, updated_by}`.
pub async fn update_settings(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let body: SettingsUpdate = edge::read_small_json(req).await?;
    let by = body.updated_by.trim();
    if by.is_empty() || by.chars().count() > bans::MAX_ACTOR {
        return Err(ApiError::invalid(
            "updated_by",
            "Name who changes the settings.",
        ));
    }
    let (current, _, _) = settings(env).await?;
    let next = Settings {
        hard_ban: body.hard_ban.unwrap_or(current.hard_ban),
        auto_watch: body.auto_watch.unwrap_or(current.auto_watch),
    };
    let now = edge::now_ms();
    d1::run(
        &db(env)?,
        "UPDATE security_settings SET hard_ban = ?1, auto_watch = ?2, updated_by = ?3, updated_at = ?4 WHERE id = 1",
        &[
            i64::from(next.hard_ban).into(),
            i64::from(next.auto_watch).into(),
            by.into(),
            now.into(),
        ],
    )
    .await?;
    edge::log(
        DOMAIN,
        "settings_changed",
        json!({ "hard_ban": next.hard_ban, "auto_watch": next.auto_watch, "updated_by": by }),
    );
    publish_snapshot(env).await?;
    Ok(settings_json(&(next, Some(by.to_string()), now)))
}

#[derive(Deserialize)]
struct EventRow {
    id: String,
    created_at: i64,
    surface: String,
    kind: String,
    signature_id: String,
    signature_label: String,
    ip: String,
    fp: String,
    browser_like: i64,
    ban_candidate: i64,
    cross_site: i64,
    status: i64,
    method: String,
    path: String,
    network: String,
    components: String,
    headers: String,
}

impl EventRow {
    fn to_json(&self) -> Value {
        let parse = |t: &str| serde_json::from_str::<Value>(t).unwrap_or_else(|_| json!({}));
        json!({
            "id": self.id, "created_at": self.created_at, "surface": self.surface, "kind": self.kind,
            "signature": { "id": self.signature_id, "label": self.signature_label },
            "ip": self.ip, "fp": self.fp, "browser_like": self.browser_like == 1,
            "ban_candidate": self.ban_candidate == 1, "cross_site": self.cross_site == 1,
            "status": self.status, "method": self.method, "path": self.path,
            "network": parse(&self.network), "components": parse(&self.components),
            "headers": parse(&self.headers),
        })
    }
}

/// `GET /v1/admin/security/events?ip=|fp=|signature=&since=&cursor=&limit=`:
/// oldest first from `since` (ms), so the Odoo sync never skips a row.
pub async fn list_events(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let limit = page_limit(query(req, "limit").as_deref());
    let (mut t, mut id) = parse_cursor(query(req, "cursor").as_deref())?;
    if let Some(since) = query(req, "since").and_then(|s| s.parse::<i64>().ok())
        && since - 1 > t
    {
        t = since - 1;
        id = "~".to_string();
    }
    let filter = bans::event_filter(query(req, "ip"), query(req, "fp"), query(req, "signature"))?;
    let db = db(env)?;
    let tail = [P::I(t), P::S(&id), P::I(limit)];
    let rows: Vec<EventRow> = match &filter {
        EventFilter::All => {
            d1::all(
                &db,
                &format!(
                    "SELECT {EVENT_COLS} FROM security_events WHERE (created_at, id) > (?1, ?2) \
                     ORDER BY created_at, id LIMIT ?3"
                ),
                &tail,
            )
            .await?
        }
        EventFilter::Ip(v) => {
            d1::all(
                &db,
                &format!(
                    "SELECT {EVENT_COLS} FROM security_events WHERE ip = ?4 AND (created_at, id) > (?1, ?2) \
                     ORDER BY created_at, id LIMIT ?3"
                ),
                &[P::I(t), P::S(&id), P::I(limit), P::S(v)],
            )
            .await?
        }
        EventFilter::Fp(v) => {
            d1::all(
                &db,
                &format!(
                    "SELECT {EVENT_COLS} FROM security_events WHERE fp = ?4 AND (created_at, id) > (?1, ?2) \
                     ORDER BY created_at, id LIMIT ?3"
                ),
                &[P::I(t), P::S(&id), P::I(limit), P::S(v)],
            )
            .await?
        }
        EventFilter::Signature(v) => {
            d1::all(
                &db,
                &format!(
                    "SELECT {EVENT_COLS} FROM security_events WHERE signature_id = ?4 AND (created_at, id) > (?1, ?2) \
                     ORDER BY created_at, id LIMIT ?3"
                ),
                &[P::I(t), P::S(&id), P::I(limit), P::S(v)],
            )
            .await?
        }
    };
    let next = (rows.len() as i64 == limit)
        .then(|| rows.last().map(|r| cursor_of(r.created_at, &r.id)))
        .flatten();
    Ok(
        json!({ "events": rows.iter().map(EventRow::to_json).collect::<Vec<_>>(), "next_cursor": next }),
    )
}
