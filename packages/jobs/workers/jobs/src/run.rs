//! The queue consumer: one message is one job. D1 is the truth about a job, so a
//! message delivered twice (or after a crash) runs the job at most once at a time
//! and never twice to the end.

use crate::r2::{R2Io, Stored};
use crate::{billing, engines, store};
use fnchain_jobs_core::{DOMAIN, errors, flow, model::Row};
use fnchain_shared_core::{ApiError, ids};
use fnchain_shared_edge as edge;
use fnchain_shared_edge::serve::EdgeRpc;
use fnchain_shared_engine::Ctx;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use worker::Env;

pub enum Next {
    Ack,
    /// Deliver again after this many seconds.
    RetryIn(u32),
}

/// Send the job's message again, later, without using a retry of the queue.
async fn defer(env: &Env, job_id: &str, delay_s: u32) {
    let msg = crate::QueueMsg {
        job_id: job_id.to_string(),
    };
    let built = worker::MessageBuilder::new(msg)
        .delay_seconds(delay_s)
        .build();
    let sent = match env.queue("JOBS") {
        Ok(q) => q.send(built).await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    if let Err(e) = sent {
        edge::log(
            DOMAIN,
            "defer_failed",
            serde_json::json!({ "job_id": job_id, "message": e }),
        );
    }
}

pub async fn consume(env: &Env, job_id: &str) -> Next {
    match consume_inner(env, job_id).await {
        Ok(next) => next,
        Err(e) => {
            // D1 or a binding failed before the job's fate was written: try again later.
            edge::log(
                DOMAIN,
                "consume_error",
                serde_json::json!({ "job_id": job_id, "code": e.code(), "message": e.message }),
            );
            Next::RetryIn(30)
        }
    }
}

async fn consume_inner(env: &Env, job_id: &str) -> Result<Next, ApiError> {
    let db = store::db(env)?;
    let Some(row) = store::get(&db, job_id).await? else {
        return Ok(Next::Ack);
    };
    let now = edge::now_ms();
    // Standard jobs give way to waiting priority jobs.
    if row.priority == 0 && row.status == "queued" && store::priority_waiting(&db).await? {
        defer(env, job_id, flow::YIELD_DELAY_S).await;
        return Ok(Next::Ack);
    }
    if !store::claim(&db, job_id, now, now - flow::STALE_RUNNING_MS).await? {
        // Running elsewhere with a fresh heartbeat: come back after it would be stale.
        return Ok(if row.status == "running" {
            Next::RetryIn(120)
        } else {
            Next::Ack
        });
    }
    let row = store::get(&db, job_id).await?.unwrap_or(row);
    if row.attempts > flow::MAX_ATTEMPTS {
        finish_err(env, &db, &row, &ApiError::of(&errors::ATTEMPTS_EXHAUSTED)).await?;
        return Ok(Next::Ack);
    }
    // The credits must still be held, and for the whole attempt. A job that waited past its first
    // hold (a long backlog) is not run: its credits are already back with the account.
    match billing::hold(env, &row).await {
        billing::Hold::Held => {}
        billing::Hold::Gone => {
            finish_err(env, &db, &row, &ApiError::of(&errors::HOLD_EXPIRED)).await?;
            return Ok(Next::Ack);
        }
        billing::Hold::Unknown => {
            store::requeue(&db, job_id).await?;
            return Ok(Next::RetryIn(30));
        }
    }
    let input: Value = store::input(&db, job_id)
        .await?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let engines = engines();
    let local = engines
        .iter()
        .find_map(|e| e.get(&row.api_id, row.api_version as u32));
    let origin = crate::host::origin_for(env, &row.api_id, row.api_version as u32);
    if local.is_none() && origin.is_none() {
        finish_err(
            env,
            &db,
            &row,
            &ApiError::of(&fnchain_shared_core::codes::API_NOT_AVAILABLE),
        )
        .await?;
        return Ok(Next::Ack);
    }
    let stored: Rc<RefCell<Option<Stored>>> = Rc::default();
    let io = R2Io {
        bucket: env
            .bucket("RESULTS")
            .map_err(edge::internal("r2 binding RESULTS"))?,
        db: Rc::new(store::db(env)?),
        account_id: row.account_id.clone(),
        mode: row.mode.clone(),
        job_id: row.id.clone(),
        stored: stored.clone(),
    };
    let ctx = Ctx::new(&row.request_id, Rc::new(EdgeRpc::new(env.clone())));
    edge::log(
        DOMAIN,
        "run",
        serde_json::json!({ "job_id": row.id, "api": row.api_id, "attempt": row.attempts, "request_id": row.request_id }),
    );
    // A job the catalog marks `"host": "vps"` computes on the engine host (ADR-045); this Worker
    // still writes the result, the job's state, the credits and the raw event.
    let io = Rc::new(io);
    let outcome = match (origin, local) {
        (Some(origin), local) => {
            let job = crate::host::HostJob {
                origin: &origin,
                request_id: &row.request_id,
                api_id: &row.api_id,
                major: row.api_version as u32,
                local,
            };
            crate::host::run(env, &job, input, &io).await
        }
        (None, Some(api)) => api.job_run(input, ctx, io).await,
        (None, None) => Err(ApiError::of(&fnchain_shared_core::codes::API_NOT_AVAILABLE)),
    };
    match outcome {
        Ok(summary) => {
            let file = stored.borrow().clone();
            match file {
                Some(f) => finish_ok(env, &db, &row, &summary, &f).await?,
                None => {
                    let e = ApiError::internal("the job finished without writing its result");
                    finish_err(env, &db, &row, &e).await?;
                }
            }
            Ok(Next::Ack)
        }
        Err(e) if e.def.retryable && row.attempts < flow::MAX_ATTEMPTS => {
            store::requeue(&db, job_id).await?;
            edge::log(
                DOMAIN,
                "attempt_failed",
                serde_json::json!({ "job_id": row.id, "attempt": row.attempts, "code": e.code(), "message": e.message }),
            );
            Ok(Next::RetryIn(flow::retry_delay_s(row.attempts)))
        }
        Err(e) => {
            finish_err(env, &db, &row, &e).await?;
            Ok(Next::Ack)
        }
    }
}

async fn finish_ok(
    env: &Env,
    db: &worker::D1Database,
    row: &Row,
    summary: &Value,
    f: &Stored,
) -> Result<(), ApiError> {
    let now = edge::now_ms();
    let done = store::Done {
        summary_json: &summary.to_string(),
        result_key: &f.key,
        result_type: &f.content_type,
        result_bytes: f.bytes as i64,
        result_rows: f.rows as i64,
        now,
        expires_at: now + flow::RESULT_TTL_MS,
    };
    if !store::succeed(db, &row.id, &done).await? {
        return Ok(());
    }
    billing::commit(env, row, now - row.created_at).await;
    billing::emit(env, row, 200, None, now).await;
    edge::log(
        DOMAIN,
        "succeeded",
        serde_json::json!({ "job_id": row.id, "api": row.api_id, "bytes": f.bytes, "rows": f.rows,
            "latency_ms": now - row.created_at, "request_id": row.request_id }),
    );
    Ok(())
}

/// A failed job costs nothing: its credits go back.
pub async fn finish_err(
    env: &Env,
    db: &worker::D1Database,
    row: &Row,
    e: &ApiError,
) -> Result<(), ApiError> {
    let now = edge::now_ms();
    if !store::fail(db, &row.id, e.code(), e.public_message(), now).await? {
        return Ok(());
    }
    billing::release(env, row).await;
    billing::emit(env, row, e.status(), Some(e.code()), now).await;
    edge::log(
        DOMAIN,
        "failed",
        serde_json::json!({ "job_id": row.id, "api": row.api_id, "code": e.code(), "message": e.message,
            "request_id": row.request_id }),
    );
    Ok(())
}

pub fn new_id(prefix: &str) -> Result<String, ApiError> {
    Ok(ids::id(prefix, &edge::random::<16>()?))
}
