//! `snapfzz-usage-indexer`: consumer of Queue `snapfzz-raw-events` (internal-contracts.md §7).
//!
//! For every batch of raw events it
//! 1. writes the batch to R2 `RAW` as NDJSON (`raw/{yyyy}/{mm}/{dd}/{hh}/{batch}.ndjson`,
//!    keyed by a hash of the event ids, so a redelivery overwrites the same object);
//! 2. writes one audit object per request, `audit/{account}/{yyyy}/{mm}/{dd}/{request}.json`
//!    (the redacted request and response, ADR-031), keyed by the request id;
//! 3. inserts each event into D1 `usage_call`, the slim log index
//!    (`INSERT OR IGNORE` on `event_id`);
//! 4. recomputes every touched `(account, mode, minute)` cell of `usage_minute`
//!    from `usage_call`.
//!
//! Steps 3 and 4 run in one D1 batch. Recomputing instead of adding makes the
//! result the same however many times an event is delivered.

use serde_json::json;
use snapfzz_shared_core::event::RawEvent;
use snapfzz_shared_edge as edge;
use snapfzz_shared_edge::d1::P;
use snapfzz_usage_core as usage;
use worker::{Context, Env, MessageBatch, Request, Response, Result, event};

pub const DOMAIN: &str = "usage";

const RECOMPUTE: &str = "INSERT INTO usage_minute (account_id, mode, api_id, api_version, key_id, minute, calls, ok, errors, credits) \
    SELECT account_id, mode, api_id, api_version, key_id, ?3, COUNT(*), SUM(ok), SUM(1 - ok), SUM(credits) \
    FROM usage_call WHERE account_id = ?1 AND mode = ?2 AND ts >= ?3 AND ts < ?3 + 60000 AND minute = ?3 \
    GROUP BY account_id, mode, api_id, api_version, key_id \
    ON CONFLICT(account_id, mode, api_id, api_version, key_id, minute) \
    DO UPDATE SET calls = excluded.calls, ok = excluded.ok, errors = excluded.errors, credits = excluded.credits";

const INSERT_CALL: &str = "INSERT OR IGNORE INTO usage_call \
    (event_id, account_id, mode, ts, minute, api_id, api_version, key_id, status, ok, credits, latency_ms, \
     method, path, error_code, channel, has_exchange, keep_days) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)";

/// A row goes when its own `keep_days` is over. `?1` is the oldest a row may
/// still be kept (`usage::CALL_RETENTION_MS`), `?2` is the base window of
/// `plans.json`, so the `ts` index narrows the scan to rows past the base.
const PRUNE: &str = "DELETE FROM usage_call WHERE event_id IN (SELECT event_id FROM usage_call \
    WHERE ts < ?2 AND (ts < ?1 OR ts + keep_days * 86400000 < ?3) LIMIT 500)";

/// Minutes past `usage::MINUTE_RETENTION_MS` of an account that has just been
/// indexed: bounded, through `usage_minute_window`. An account with no new
/// events keeps what it has; that is bounded by what it already had.
const PRUNE_MINUTES: &str = "DELETE FROM usage_minute WHERE (account_id, mode, api_id, api_version, key_id, minute) IN \
    (SELECT account_id, mode, api_id, api_version, key_id, minute FROM usage_minute \
     WHERE account_id = ?1 AND mode = ?2 AND minute < ?3 LIMIT 200)";

/// What one batch did, for the log line.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub received: usize,
    pub unique: usize,
    pub late: usize,
    pub minutes: usize,
    pub credits: i64,
    pub audited: usize,
}

async fn archive(
    env: &Env,
    events: &[RawEvent],
) -> std::result::Result<String, snapfzz_shared_core::ApiError> {
    let first = events
        .iter()
        .map(|e| e.ts)
        .min()
        .unwrap_or_else(edge::now_ms);
    let key = usage::r2_key(first, &usage::batch_id(events));
    let bucket = env
        .bucket("RAW")
        .map_err(edge::internal("r2 binding RAW"))?;
    bucket
        .put(&key, usage::ndjson(events).into_bytes())
        .execute()
        .await
        .map_err(edge::internal("r2 put"))?;
    Ok(key)
}

/// One object per request with an exchange, written before the index rows so a
/// row never points at a missing object. The key is made from the event, so a
/// redelivery overwrites the same object.
async fn audit(
    env: &Env,
    events: &[RawEvent],
) -> std::result::Result<usize, snapfzz_shared_core::ApiError> {
    let bucket = env
        .bucket("RAW")
        .map_err(edge::internal("r2 binding RAW"))?;
    let mut puts = Vec::new();
    for e in events {
        let Some(object) = usage::audit::object(e) else {
            continue;
        };
        let key = usage::audit::key(&e.account_id, e.ts, &e.event_id);
        let bytes = serde_json::to_vec(&object).map_err(edge::internal("audit json"))?;
        let bucket = bucket.clone();
        puts.push(async move { bucket.put(&key, bytes).execute().await });
    }
    let n = puts.len();
    for r in futures::future::join_all(puts).await {
        r.map_err(edge::internal("r2 put audit"))?;
    }
    Ok(n)
}

async fn index(
    env: &Env,
    events: &[RawEvent],
    now: i64,
) -> std::result::Result<usize, snapfzz_shared_core::ApiError> {
    let db = env.d1("CORE").map_err(edge::internal("d1 binding CORE"))?;
    let mut stmts = Vec::with_capacity(events.len() * 2 + 1);
    for e in events {
        let c = usage::CallRow::from(e);
        stmts.push(edge::d1::stmt(
            &db,
            INSERT_CALL,
            &[
                P::S(&c.event_id),
                P::S(&c.account_id),
                P::S(c.mode.as_str()),
                P::I(c.ts),
                P::I(c.minute),
                P::S(&c.api_id),
                P::I(i64::from(c.api_version)),
                P::S(&c.key_id),
                P::I(i64::from(c.status)),
                P::I(i64::from(c.ok)),
                P::I(c.credits),
                P::I(c.latency_ms),
                P::S(&c.method),
                P::S(&c.path),
                c.error_code.as_deref().into(),
                P::S(c.channel.as_str()),
                P::I(i64::from(c.has_exchange)),
                P::I(c.keep_days),
            ],
        )?);
    }
    let cells = usage::cells(events);
    for c in &cells {
        stmts.push(edge::d1::stmt(
            &db,
            RECOMPUTE,
            &[P::S(&c.account_id), P::S(c.mode.as_str()), P::I(c.minute)],
        )?);
    }
    let mut accounts: Vec<(&str, &str)> = cells
        .iter()
        .map(|c| (c.account_id.as_str(), c.mode.as_str()))
        .collect();
    accounts.dedup();
    for (account, mode) in accounts {
        stmts.push(edge::d1::stmt(
            &db,
            PRUNE_MINUTES,
            &[
                P::S(account),
                P::S(mode),
                P::I(now - usage::MINUTE_RETENTION_MS),
            ],
        )?);
    }
    stmts.push(edge::d1::stmt(
        &db,
        PRUNE,
        &[
            P::I(now - usage::CALL_RETENTION_MS),
            P::I(
                now - snapfzz_shared_core::pricing::Pricing::get()
                    .logs
                    .base_retention_days
                    * usage::DAY_MS,
            ),
            P::I(now),
        ],
    )?);
    edge::d1::batch(&db, stmts).await?;
    Ok(cells.len())
}

/// Process the events of one queue batch.
pub async fn process(
    env: &Env,
    received: Vec<RawEvent>,
) -> std::result::Result<Outcome, snapfzz_shared_core::ApiError> {
    let mut out = Outcome {
        received: received.len(),
        ..Outcome::default()
    };
    let events = usage::dedupe(received);
    out.unique = events.len();
    if events.is_empty() {
        return Ok(out);
    }
    archive(env, &events).await?;
    let now = edge::now_ms();
    let cutoff = now - usage::LATE_CUTOFF_MS;
    let (fresh, late): (Vec<RawEvent>, Vec<RawEvent>) =
        events.into_iter().partition(|e| e.ts >= cutoff);
    out.late = late.len();
    out.credits = usage::aggregate(&fresh).iter().map(|r| r.credits).sum();
    if !fresh.is_empty() {
        // Late events have no index row, so nothing could open their object.
        out.audited = audit(env, &fresh).await?;
        out.minutes = index(env, &fresh, now).await?;
    }
    Ok(out)
}

#[event(queue)]
async fn queue(batch: MessageBatch<RawEvent>, env: Env, _ctx: Context) -> Result<()> {
    let started = edge::now_ms();
    let mut events = Vec::new();
    let mut malformed = 0usize;
    for m in batch.iter() {
        match m {
            Ok(m) => events.push(m.into_body()),
            Err(_) => malformed += 1,
        }
    }
    match process(&env, events).await {
        Ok(o) => {
            edge::log(
                DOMAIN,
                "indexed",
                json!({ "received": o.received, "unique": o.unique, "late": o.late, "malformed": malformed,
                    "minutes": o.minutes, "credits": o.credits, "audited": o.audited, "latency_ms": edge::now_ms() - started }),
            );
            batch.ack_all();
        }
        Err(e) => {
            edge::log(
                DOMAIN,
                "index_failed",
                json!({ "code": e.code(), "message": e.message, "received": batch.messages().map_or(0, |m| m.len()) }),
            );
            batch.retry_all();
        }
    }
    Ok(())
}

#[event(fetch)]
async fn fetch(req: Request, _env: Env, _ctx: Context) -> Result<Response> {
    let rid = edge::request_id(&req);
    if req.path() == "/health" {
        return edge::json(
            200,
            &json!({ "ok": true, "version": snapfzz_shared_core::VERSION }),
            &rid,
        );
    }
    edge::error(
        &snapfzz_shared_core::ApiError::of(&snapfzz_shared_core::codes::ROUTE_NOT_FOUND),
        DOMAIN,
        &rid,
    )
}
