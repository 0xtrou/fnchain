//! D1 `snapfzz-status` (binding `STATUS`): the only store of the status domain.
//! Tables are in `packages/status/migrations/0500_status.sql`.

use serde::Deserialize;
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_edge::d1;
use snapfzz_status_core::check::{self, Check, Run, Transition};
use snapfzz_status_core::hist::Hist;
use snapfzz_status_core::tally::{Rollup, Tally, days_from_hours, rollups};
use snapfzz_status_core::view::{self, Incident, Inputs, View};
use snapfzz_status_core::{BAR_DAYS, DAY_MS, HOUR_MS, KEEP_DETAIL_DAYS, MINUTE_MS, floor};
use worker::{D1Database, Env};

/// Hours rolled up in one run at most, so that catching up after a long gap
/// stays within one alarm's CPU time.
const MAX_HOURS_PER_RUN: i64 = 6;

pub fn db(env: &Env) -> ApiResult<D1Database> {
    env.d1("STATUS")
        .map_err(|e| ApiError::internal(format!("d1 binding STATUS: {e}")))
}

#[derive(Deserialize)]
struct RunRow {
    minute: i64,
    body: String,
}

#[derive(Deserialize)]
struct RollupRow {
    at: i64,
    component: String,
    up: i64,
    slow: i64,
    down: i64,
    lat: String,
}

#[derive(Deserialize)]
struct IncidentRow {
    id: i64,
    component: String,
    started: i64,
    ended: Option<i64>,
}

#[derive(Deserialize)]
struct MaxRow {
    at: Option<i64>,
}

#[derive(Deserialize)]
struct ValueRow {
    value: String,
}

fn bad(e: String) -> ApiError {
    ApiError::internal(e)
}

fn to_run(r: RunRow) -> ApiResult<Run> {
    Ok(Run {
        minute: r.minute,
        checks: check::decode(&r.body).map_err(bad)?,
    })
}

fn to_rollup(r: RollupRow) -> ApiResult<Rollup> {
    let n = |v: i64| u32::try_from(v).map_err(|_| ApiError::internal("negative count in rollup"));
    Ok(Rollup {
        at: r.at,
        component: r.component,
        tally: Tally {
            up: n(r.up)?,
            slow: n(r.slow)?,
            down: n(r.down)?,
            lat: Hist::decode(&r.lat).map_err(bad)?,
        },
    })
}

fn to_incident(r: IncidentRow) -> Incident {
    Incident {
        id: r.id,
        component: r.component,
        started: r.started,
        ended: r.ended,
    }
}

/// The latest run within the kept detail.
async fn last_run(db: &D1Database, now: i64) -> ApiResult<Option<Run>> {
    d1::first::<RunRow>(
        db,
        "SELECT minute, body FROM status_check WHERE minute >= ?1 ORDER BY minute DESC LIMIT 1",
        &[(now - KEEP_DETAIL_DAYS * DAY_MS).into()],
    )
    .await?
    .map(to_run)
    .transpose()
}

async fn runs(db: &D1Database, from: i64, to: i64) -> ApiResult<Vec<Run>> {
    d1::all::<RunRow>(
        db,
        "SELECT minute, body FROM status_check WHERE minute >= ?1 AND minute < ?2 ORDER BY minute",
        &[from.into(), to.into()],
    )
    .await?
    .into_iter()
    .map(to_run)
    .collect()
}

async fn hours(db: &D1Database, from: i64, to: i64) -> ApiResult<Vec<Rollup>> {
    d1::all::<RollupRow>(
        db,
        "SELECT hour AS at, component, up, slow, down, lat FROM status_hour WHERE hour >= ?1 AND hour < ?2",
        &[from.into(), to.into()],
    )
    .await?
    .into_iter()
    .map(to_rollup)
    .collect()
}

async fn days(db: &D1Database, from: i64) -> ApiResult<Vec<Rollup>> {
    d1::all::<RollupRow>(
        db,
        "SELECT day AS at, component, up, slow, down, lat FROM status_day WHERE day >= ?1",
        &[from.into()],
    )
    .await?
    .into_iter()
    .map(to_rollup)
    .collect()
}

async fn last_hour(db: &D1Database) -> ApiResult<Option<i64>> {
    Ok(
        d1::first::<MaxRow>(db, "SELECT MAX(hour) AS at FROM status_hour", &[])
            .await?
            .and_then(|r| r.at),
    )
}

async fn last_day(db: &D1Database) -> ApiResult<Option<i64>> {
    Ok(
        d1::first::<MaxRow>(db, "SELECT MAX(day) AS at FROM status_day", &[])
            .await?
            .and_then(|r| r.at),
    )
}

/// Incidents still open. Read through the partial index, so only open rows are read.
async fn open_incidents(db: &D1Database) -> ApiResult<Vec<Incident>> {
    Ok(d1::all::<IncidentRow>(
        db,
        "SELECT id, component, started, ended FROM status_incident WHERE ended IS NULL",
        &[],
    )
    .await?
    .into_iter()
    .map(to_incident)
    .collect())
}

/// The first stored minute at or after `from`.
async fn first_run_from(db: &D1Database, from: i64) -> ApiResult<Option<i64>> {
    Ok(d1::first::<MaxRow>(
        db,
        "SELECT minute AS at FROM status_check WHERE minute >= ?1 ORDER BY minute LIMIT 1",
        &[from.into()],
    )
    .await?
    .and_then(|r| r.at))
}

fn rollup_stmt(
    db: &D1Database,
    table_sql: &str,
    r: &Rollup,
) -> ApiResult<worker::D1PreparedStatement> {
    let lat = r.tally.lat.encode();
    d1::stmt(
        db,
        table_sql,
        &[
            r.at.into(),
            r.component.as_str().into(),
            i64::from(r.tally.up).into(),
            i64::from(r.tally.slow).into(),
            i64::from(r.tally.down).into(),
            lat.as_str().into(),
        ],
    )
}

const UPSERT_HOUR: &str = "INSERT OR REPLACE INTO status_hour (hour, component, up, slow, down, lat) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
const UPSERT_DAY: &str = "INSERT OR REPLACE INTO status_day (day, component, up, slow, down, lat) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

/// What one run changed, for the log line.
#[derive(Default)]
pub struct Recorded {
    pub duplicate: bool,
    pub opened: Vec<String>,
    pub closed: Vec<String>,
    pub hours: usize,
    pub days: usize,
}

/// Store one run: the minute row, incident changes, rollups of finished hours
/// and days, and once an hour the pruning of old detail.
pub async fn record(db: &D1Database, run: &Run) -> ApiResult<Recorded> {
    let mut out = Recorded::default();
    let prev = last_run(db, run.minute).await?;
    let body = check::encode(&run.checks);
    let inserted = d1::run(
        db,
        "INSERT OR IGNORE INTO status_check (minute, body) VALUES (?1, ?2)",
        &[run.minute.into(), body.as_str().into()],
    )
    .await?;
    if inserted == 0 {
        out.duplicate = true;
        return Ok(out);
    }
    let since = run.minute.to_string();
    d1::run(
        db,
        "INSERT OR IGNORE INTO status_meta (key, value) VALUES ('since', ?1)",
        &[since.as_str().into()],
    )
    .await?;

    let prev = prev.filter(|p| p.minute == run.minute - MINUTE_MS);
    let open_all = open_incidents(db).await?;
    let mut stmts = Vec::new();
    for c in &run.checks {
        let open: Vec<&Incident> = open_all.iter().filter(|i| i.component == c.c).collect();
        let before = prev
            .as_ref()
            .and_then(|p| p.get(&c.c))
            .map(|k: &Check| k.st);
        match check::transition(before, c.st, run.minute, !open.is_empty()) {
            Transition::Open { started } => {
                stmts.push(d1::stmt(
                    db,
                    "INSERT INTO status_incident (component, started) VALUES (?1, ?2)",
                    &[c.c.as_str().into(), started.into()],
                )?);
                out.opened.push(c.c.clone());
            }
            Transition::Close { ended } => {
                for i in &open {
                    stmts.push(d1::stmt(
                        db,
                        "UPDATE status_incident SET ended = ?1 WHERE id = ?2",
                        &[ended.into(), i.id.into()],
                    )?);
                }
                out.closed.push(c.c.clone());
            }
            Transition::None => {}
        }
    }
    if !stmts.is_empty() {
        d1::batch(db, stmts).await?;
    }
    roll_up(db, run.minute, &mut out).await?;
    if run.minute % HOUR_MS == 0 {
        let keep = run.minute - KEEP_DETAIL_DAYS * DAY_MS;
        d1::run(
            db,
            "DELETE FROM status_check WHERE minute < ?1",
            &[keep.into()],
        )
        .await?;
        d1::run(
            db,
            "DELETE FROM status_hour WHERE hour < ?1",
            &[keep.into()],
        )
        .await?;
    }
    Ok(out)
}

/// Hours before the current one that have no rollup yet, then days whose
/// hours are all rolled up.
async fn roll_up(db: &D1Database, minute: i64, out: &mut Recorded) -> ApiResult<()> {
    let oldest = floor(minute - KEEP_DETAIL_DAYS * DAY_MS, DAY_MS);
    let current_hour = floor(minute, HOUR_MS);
    let start = last_hour(db)
        .await?
        .map_or(oldest, |h| h + HOUR_MS)
        .max(oldest);
    // Skip hours without any run (the probe was not running), so a gap never stops the rollups.
    let from = first_run_from(db, start)
        .await?
        .map_or(current_hour, |m| floor(m, HOUR_MS))
        .min(current_hour);
    let to = current_hour.min(from + MAX_HOURS_PER_RUN * HOUR_MS);
    if from < to {
        let rows = rollups(&runs(db, from, to).await?, HOUR_MS);
        out.hours = rows.len();
        let stmts = rows
            .iter()
            .map(|r| rollup_stmt(db, UPSERT_HOUR, r))
            .collect::<ApiResult<Vec<_>>>()?;
        if !stmts.is_empty() {
            d1::batch(db, stmts).await?;
        }
    }
    let today = floor(minute, DAY_MS);
    let day_from = last_day(db)
        .await?
        .map_or(oldest, |d| d + DAY_MS)
        .max(oldest);
    // A day is rolled up only once all its hours are.
    let day_to = today.min(floor(to, DAY_MS));
    if day_from < day_to {
        let rows = days_from_hours(&hours(db, day_from, day_to).await?);
        if !rows.is_empty() {
            out.days = rows.len();
            let stmts = rows
                .iter()
                .map(|r| rollup_stmt(db, UPSERT_DAY, r))
                .collect::<ApiResult<Vec<_>>>()?;
            d1::batch(db, stmts).await?;
        }
    }
    Ok(())
}

/// The public view at `now`, from rollups plus the runs not rolled up yet.
pub async fn view(db: &D1Database, now: i64) -> ApiResult<View> {
    let hour = floor(now, HOUR_MS);
    let today = floor(now, DAY_MS);
    let oldest = now - KEEP_DETAIL_DAYS * DAY_MS;
    let last = last_run(db, now).await?;
    let since = d1::first::<ValueRow>(db, "SELECT value FROM status_meta WHERE key = 'since'", &[])
        .await?
        .and_then(|r| r.value.parse::<i64>().ok());
    let runs_from = last_hour(db)
        .await?
        .map_or(hour - 2 * HOUR_MS, |h| h + HOUR_MS)
        .clamp(hour - 2 * HOUR_MS, hour);
    let hours_from = last_day(db)
        .await?
        .map_or(today, |d| d + DAY_MS)
        .min(hour - 23 * HOUR_MS)
        .max(oldest);
    let recent = runs(db, runs_from, now + MINUTE_MS).await?;
    let hour_rows = hours(db, hours_from, hour + HOUR_MS).await?;
    let day_rows = days(db, today - (BAR_DAYS - 1) * DAY_MS).await?;
    let mut incidents: Vec<Incident> = d1::all::<IncidentRow>(
        db,
        "SELECT id, component, started, ended FROM status_incident WHERE started >= ?1 ORDER BY started DESC LIMIT 500",
        &[(today - (BAR_DAYS - 1) * DAY_MS).into()],
    )
    .await?
    .into_iter()
    .map(to_incident)
    .collect();
    for i in open_incidents(db).await? {
        if !incidents.iter().any(|x| x.id == i.id) {
            incidents.push(i);
        }
    }
    Ok(view::build(&Inputs {
        now,
        since,
        last: last.as_ref(),
        runs: &recent,
        hours: &hour_rows,
        days: &day_rows,
        incidents: &incidents,
    }))
}
