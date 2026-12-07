//! D1 access of the jobs domain: table `job` and `upload` (migrations/0700_jobs.sql).

use serde::Deserialize;
use snapfzz_jobs_core::model::Row;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_edge::d1;
use worker::{D1Database, Env};

pub fn db(env: &Env) -> Result<D1Database, ApiError> {
    env.d1("CORE")
        .map_err(snapfzz_shared_edge::internal("d1 binding CORE"))
}

const COLS: &str = "id, account_id, mode, api_id, api_version, status, priority, progress, units, request_id, key_id, \
    reservation_id, credits, list_credits, tier, channel, colo, attempts, summary_json, result_key, result_type, \
    result_bytes, result_rows, error_code, error_message, created_at, started_at, finished_at, expires_at";

#[derive(Deserialize)]
struct Count {
    n: i64,
}

pub struct NewJob<'a> {
    pub id: &'a str,
    pub account_id: &'a str,
    pub mode: &'a str,
    pub api_id: &'a str,
    pub api_version: i64,
    pub priority: bool,
    pub units: i64,
    pub input_json: &'a str,
    pub input_hash: &'a str,
    pub request_id: &'a str,
    pub idempotency_key: Option<&'a str>,
    pub key_id: &'a str,
    pub reservation_id: &'a str,
    pub credits: i64,
    pub list_credits: i64,
    pub tier: &'a str,
    pub channel: &'a str,
    pub colo: &'a str,
    pub now: i64,
    pub expires_at: i64,
}

pub async fn insert(db: &D1Database, j: &NewJob<'_>) -> Result<(), ApiError> {
    d1::run(
        db,
        "INSERT INTO job (id, account_id, mode, api_id, api_version, status, priority, units, input_json, input_hash, \
         request_id, idempotency_key, key_id, reservation_id, credits, list_credits, tier, channel, colo, created_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, 'queued', ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        &[
            j.id.into(),
            j.account_id.into(),
            j.mode.into(),
            j.api_id.into(),
            j.api_version.into(),
            i64::from(j.priority).into(),
            j.units.into(),
            j.input_json.into(),
            j.input_hash.into(),
            j.request_id.into(),
            j.idempotency_key.into(),
            j.key_id.into(),
            j.reservation_id.into(),
            j.credits.into(),
            j.list_credits.into(),
            j.tier.into(),
            j.channel.into(),
            j.colo.into(),
            j.now.into(),
            j.expires_at.into(),
        ],
    )
    .await
    .map(|_| ())
}

/// The job that already has this Idempotency-Key, with the hash of its input.
pub async fn by_idempotency(
    db: &D1Database,
    account: &str,
    mode: &str,
    key: &str,
) -> Result<Option<(Row, String)>, ApiError> {
    #[derive(Deserialize)]
    struct Hash {
        input_hash: String,
    }
    let Some(row) = d1::first::<Row>(
        db,
        &format!(
            "SELECT {COLS} FROM job WHERE account_id = ?1 AND mode = ?2 AND idempotency_key = ?3"
        ),
        &[account.into(), mode.into(), key.into()],
    )
    .await?
    else {
        return Ok(None);
    };
    let hash = d1::first::<Hash>(
        db,
        "SELECT input_hash FROM job WHERE id = ?1",
        &[(&row.id).into()],
    )
    .await?
    .map(|h| h.input_hash)
    .unwrap_or_default();
    Ok(Some((row, hash)))
}

pub async fn active_count(db: &D1Database, account: &str, mode: &str) -> Result<i64, ApiError> {
    let c = d1::first::<Count>(
        db,
        "SELECT COUNT(*) AS n FROM job WHERE account_id = ?1 AND mode = ?2 AND status IN ('queued', 'running')",
        &[account.into(), mode.into()],
    )
    .await?;
    Ok(c.map_or(0, |c| c.n))
}

/// Bytes of the account's uploads that have not expired.
pub async fn held_upload_bytes(
    db: &D1Database,
    account: &str,
    mode: &str,
    now: i64,
) -> Result<i64, ApiError> {
    let c = d1::first::<Count>(
        db,
        "SELECT COALESCE(SUM(bytes), 0) AS n FROM upload WHERE account_id = ?1 AND mode = ?2 AND expires_at > ?3",
        &[account.into(), mode.into(), now.into()],
    )
    .await?;
    Ok(c.map_or(0, |c| c.n))
}

pub async fn priority_waiting(db: &D1Database) -> Result<bool, ApiError> {
    let c = d1::first::<Count>(
        db,
        "SELECT COUNT(*) AS n FROM job WHERE status = 'queued' AND priority = 1",
        &[],
    )
    .await?;
    Ok(c.is_some_and(|c| c.n > 0))
}

pub async fn get(db: &D1Database, id: &str) -> Result<Option<Row>, ApiError> {
    d1::first(
        db,
        &format!("SELECT {COLS} FROM job WHERE id = ?1"),
        &[id.into()],
    )
    .await
}

pub async fn get_for(
    db: &D1Database,
    id: &str,
    account: &str,
    mode: &str,
) -> Result<Option<Row>, ApiError> {
    Ok(get(db, id)
        .await?
        .filter(|r| r.account_id == account && r.mode == mode))
}

pub async fn list(
    db: &D1Database,
    account: &str,
    mode: &str,
    before: i64,
    limit: i64,
) -> Result<Vec<Row>, ApiError> {
    d1::all(
        db,
        &format!(
            "SELECT {COLS} FROM job WHERE account_id = ?1 AND mode = ?2 AND created_at < ?3 \
             ORDER BY created_at DESC LIMIT ?4"
        ),
        &[account.into(), mode.into(), before.into(), limit.into()],
    )
    .await
}

pub async fn input(db: &D1Database, id: &str) -> Result<Option<String>, ApiError> {
    #[derive(Deserialize)]
    struct In {
        input_json: String,
    }
    Ok(
        d1::first::<In>(db, "SELECT input_json FROM job WHERE id = ?1", &[id.into()])
            .await?
            .map(|i| i.input_json),
    )
}

/// Take a queued job (or a running one nobody has touched for a while).
/// `false`: another delivery has it, or it is done.
pub async fn claim(
    db: &D1Database,
    id: &str,
    now: i64,
    stale_before: i64,
) -> Result<bool, ApiError> {
    let n = d1::run(
        db,
        "UPDATE job SET status = 'running', attempts = attempts + 1, started_at = COALESCE(started_at, ?2), \
         heartbeat_at = ?2 WHERE id = ?1 AND (status = 'queued' OR (status = 'running' AND heartbeat_at < ?3))",
        &[id.into(), now.into(), stale_before.into()],
    )
    .await?;
    Ok(n == 1)
}

pub async fn progress(db: &D1Database, id: &str, percent: i64, now: i64) -> Result<(), ApiError> {
    d1::run(
        db,
        "UPDATE job SET progress = ?2, heartbeat_at = ?3 WHERE id = ?1 AND status = 'running'",
        &[id.into(), percent.into(), now.into()],
    )
    .await
    .map(|_| ())
}

/// Put a running job back in the queue after a failed attempt that may work again.
pub async fn requeue(db: &D1Database, id: &str) -> Result<(), ApiError> {
    d1::run(
        db,
        "UPDATE job SET status = 'queued' WHERE id = ?1 AND status = 'running'",
        &[id.into()],
    )
    .await
    .map(|_| ())
}

pub struct Done<'a> {
    pub summary_json: &'a str,
    pub result_key: &'a str,
    pub result_type: &'a str,
    pub result_bytes: i64,
    pub result_rows: i64,
    pub now: i64,
    pub expires_at: i64,
}

pub async fn succeed(db: &D1Database, id: &str, d: &Done<'_>) -> Result<bool, ApiError> {
    let n = d1::run(
        db,
        "UPDATE job SET status = 'succeeded', progress = 100, summary_json = ?2, result_key = ?3, result_type = ?4, \
         result_bytes = ?5, result_rows = ?6, finished_at = ?7, expires_at = ?8, input_json = '{}' \
         WHERE id = ?1 AND status = 'running'",
        &[
            id.into(),
            d.summary_json.into(),
            d.result_key.into(),
            d.result_type.into(),
            d.result_bytes.into(),
            d.result_rows.into(),
            d.now.into(),
            d.expires_at.into(),
        ],
    )
    .await?;
    Ok(n == 1)
}

pub async fn fail(
    db: &D1Database,
    id: &str,
    code: &str,
    message: &str,
    now: i64,
) -> Result<bool, ApiError> {
    let n = d1::run(
        db,
        "UPDATE job SET status = 'failed', error_code = ?2, error_message = ?3, finished_at = ?4, input_json = '{}' \
         WHERE id = ?1 AND status IN ('queued', 'running')",
        &[id.into(), code.into(), message.into(), now.into()],
    )
    .await?;
    Ok(n == 1)
}

pub async fn cancel(db: &D1Database, id: &str, now: i64) -> Result<bool, ApiError> {
    let n = d1::run(
        db,
        "UPDATE job SET status = 'cancelled', finished_at = ?2, input_json = '{}' WHERE id = ?1 AND status = 'queued'",
        &[id.into(), now.into()],
    )
    .await?;
    Ok(n == 1)
}

pub async fn insert_upload(
    db: &D1Database,
    id: &str,
    account: &str,
    mode: &str,
    key: &str,
    size: (i64, i64),
    now: i64,
) -> Result<(), ApiError> {
    d1::run(
        db,
        "INSERT INTO upload (id, account_id, mode, r2_key, bytes, rows, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        &[
            id.into(),
            account.into(),
            mode.into(),
            key.into(),
            size.0.into(),
            size.1.into(),
            now.into(),
            (now + snapfzz_jobs_core::flow::UPLOAD_TTL_MS).into(),
        ],
    )
    .await?;
    // Old rows go in small steps, so that no request does a long delete.
    d1::run(
        db,
        "DELETE FROM upload WHERE id IN (SELECT id FROM upload WHERE expires_at < ?1 LIMIT 50)",
        &[now.into()],
    )
    .await
    .map(|_| ())
}

pub async fn upload(
    db: &D1Database,
    id: &str,
    account: &str,
    mode: &str,
    now: i64,
) -> Result<Option<(String, i64)>, ApiError> {
    #[derive(Deserialize)]
    struct U {
        r2_key: String,
        rows: i64,
        account_id: String,
        mode: String,
        expires_at: i64,
    }
    let u = d1::first::<U>(
        db,
        "SELECT r2_key, rows, account_id, mode, expires_at FROM upload WHERE id = ?1",
        &[id.into()],
    )
    .await?;
    Ok(
        u.filter(|u| u.account_id == account && u.mode == mode && u.expires_at > now)
            .map(|u| (u.r2_key, u.rows)),
    )
}
