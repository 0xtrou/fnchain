//! `fnchain-security-security` (ADR-033): stores the watch events the edge
//! guards report, keeps the owner's bans and settings, and writes the ban
//! snapshot to KV `KEYS` after every change. No public route of its own: the
//! gateway forwards `/v1/admin/security/*`, and the Workers report through the
//! `SECURITY` service binding.

mod admin;

use fnchain_security_core::DOMAIN;
use fnchain_security_core::event::{MAX_BATCH, SecurityEvent};
use fnchain_shared_core::{ApiError, codes, internal};
use fnchain_shared_edge::d1::{self, P};
use fnchain_shared_edge::{self as edge};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{Context, D1Database, Env, Method, Request, Response, event};

/// Watch events are kept this long.
const EVENT_RETENTION_MS: i64 = 90 * 24 * 3_600_000;

pub(crate) fn db(env: &Env) -> Result<D1Database, ApiError> {
    env.d1("CORE").map_err(edge::internal("d1 binding CORE"))
}

#[derive(Deserialize)]
struct Batch {
    events: Vec<Value>,
}

/// The ingest takes the platform's internal signature, or the same scheme
/// signed with `SECURITY_INGEST_SECRET`: the web app holds only that one, so
/// it can report events and nothing else.
fn ingest_signed(req: &Request, env: &Env, body: &[u8]) -> bool {
    if edge::internal_signed(req, env, body) {
        return true;
    }
    let Ok(secret) = edge::secret(env, "SECURITY_INGEST_SECRET") else {
        return false;
    };
    let header = req
        .headers()
        .get(internal::HEADER)
        .ok()
        .flatten()
        .unwrap_or_default();
    let query = req
        .url()
        .ok()
        .and_then(|u| u.query().map(str::to_string))
        .unwrap_or_default();
    internal::verify(
        &secret,
        edge::now_ms(),
        "POST",
        &req.path(),
        &query,
        body,
        &header,
    )
}

const INSERT_EVENT: &str = "INSERT INTO security_events (id, created_at, surface, kind, signature_id, signature_label, ip, fp, browser_like, ban_candidate, cross_site, status, method, path, network, components, headers) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17) ON CONFLICT(id) DO NOTHING";

/// `POST /internal/security/events {events}`: idempotent on the event id.
/// An event that does not pass the shape check is dropped and logged.
async fn ingest(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let bytes = edge::read_body(req, edge::MAX_SMALL_BODY).await?;
    if !ingest_signed(req, env, &bytes) {
        return Err(ApiError::of(&codes::INTERNAL_ONLY));
    }
    let batch: Batch = edge::parse_json(&bytes)?;
    let db = db(env)?;
    let mut stmts = Vec::new();
    let mut dropped = 0;
    for raw in batch.events.into_iter().take(MAX_BATCH) {
        let e: SecurityEvent = match serde_json::from_value(raw) {
            Ok(e) => e,
            Err(_) => {
                dropped += 1;
                continue;
            }
        };
        if let Err(why) = e.check() {
            edge::log(DOMAIN, "event_dropped", json!({ "reason": why }));
            dropped += 1;
            continue;
        }
        let (network, components, headers) =
            (text(&e.network), text(&e.components), text(&e.headers));
        stmts.push(d1::stmt(
            &db,
            INSERT_EVENT,
            &[
                (&e.id).into(),
                e.at.into(),
                e.surface.as_str().into(),
                e.kind.as_str().into(),
                (&e.signature_id).into(),
                (&e.signature_label).into(),
                (&e.ip).into(),
                (&e.fp).into(),
                i64::from(e.browser_like).into(),
                i64::from(e.ban_candidate).into(),
                i64::from(e.cross_site).into(),
                i64::from(e.status).into(),
                (&e.method).into(),
                (&e.path).into(),
                P::S(&network),
                P::S(&components),
                P::S(&headers),
            ],
        )?);
    }
    let stored = stmts.len();
    if !stmts.is_empty() {
        d1::batch(&db, stmts).await?;
    }
    // Retention: a small slice per ingest keeps the table bounded without a cron.
    d1::run(
        &db,
        "DELETE FROM security_events WHERE id IN (SELECT id FROM security_events WHERE created_at < ?1 ORDER BY created_at LIMIT 200)",
        &[(edge::now_ms() - EVENT_RETENTION_MS).into()],
    )
    .await?;
    Ok(json!({ "stored": stored, "dropped": dropped }))
}

/// JSON text of a map or struct; these always serialize.
fn text<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string())
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: Context) -> worker::Result<Response> {
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let path = req.path();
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
        json!({ "method": method.to_string(), "path": path, "status": status, "code": code,
                "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    edge::respond(result, DOMAIN, &rid)
}

async fn route(
    req: &mut Request,
    env: &Env,
    method: &Method,
    path: &str,
    rid: &str,
) -> Result<Response, ApiError> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let out =
        |status: u16, v: Value| edge::json(status, &v, rid).map_err(edge::internal("response"));
    match (method, parts.as_slice()) {
        (Method::Post, ["internal", "security", "events"]) => out(200, ingest(req, env).await?),
        (Method::Get, ["v1", "admin", "security", "bans"]) => {
            admin::require_admin(req, env)?;
            out(200, admin::list_bans(req, env).await?)
        }
        (Method::Post, ["v1", "admin", "security", "bans"]) => {
            admin::require_admin(req, env)?;
            let (status, body) = admin::add_ban(req, env).await?;
            out(status, body)
        }
        (Method::Delete, ["v1", "admin", "security", "bans", id]) => {
            admin::require_admin(req, env)?;
            out(200, admin::remove_ban(req, env, id).await?)
        }
        (Method::Get, ["v1", "admin", "security", "events"]) => {
            admin::require_admin(req, env)?;
            out(200, admin::list_events(req, env).await?)
        }
        (Method::Get, ["v1", "admin", "security", "settings"]) => {
            admin::require_admin(req, env)?;
            out(200, admin::settings_json(&admin::settings(env).await?))
        }
        (Method::Put, ["v1", "admin", "security", "settings"]) => {
            admin::require_admin(req, env)?;
            out(200, admin::update_settings(req, env).await?)
        }
        (Method::Post, ["v1", "admin", "security", "snapshot"]) => {
            admin::require_admin(req, env)?;
            out(200, admin::publish_snapshot(env).await?)
        }
        (Method::Get, ["health"]) => out(
            200,
            json!({ "ok": true, "domain": DOMAIN, "version": fnchain_shared_core::VERSION }),
        ),
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}
