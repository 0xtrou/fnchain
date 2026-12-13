//! `fnchain-jobs-jobs`: queued APIs (`queue-r2`, ADR-007, ADR-014).
//!
//! - `POST /internal/jobs/submit`: validate, reserve a place, queue (`submit.rs`).
//! - `POST /internal/jobs/{get,list,cancel,result}` and `PUT /internal/uploads`:
//!   what the gateway forwards from `/v1/jobs/*` and `/v1/uploads` after it has
//!   checked the key. The account comes in the signed body (or query).
//! - the queue consumers of `fnchain-jobs` and `fnchain-jobs-priority` run the job (`run.rs`).

mod billing;
mod host;
mod r2;
mod run;
mod store;
mod submit;

use fnchain_jobs_core::model::{self, Status};
use fnchain_jobs_core::{DOMAIN, errors, flow};
use fnchain_shared_core::time::rfc3339;
use fnchain_shared_core::{ApiError, codes};
use fnchain_shared_edge as edge;
use fnchain_shared_engine::Engine;
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{
    Context, Env, MessageBatch, MessageExt, Method, QueueRetryOptionsBuilder, Request, Response,
    event,
};

/// The engines that have job APIs. A domain Worker serves its engine for synchronous calls;
/// the jobs Worker runs the job APIs of every domain.
pub(crate) fn engines() -> Vec<Engine> {
    vec![fnchain_evm_core::engine()]
}

#[derive(Serialize, Deserialize)]
pub struct QueueMsg {
    pub job_id: String,
}

#[derive(Deserialize)]
struct Who {
    account_id: String,
    mode: String,
    #[serde(default)]
    job_id: String,
    #[serde(default)]
    before: Option<i64>,
    #[serde(default)]
    limit: Option<i64>,
}

async fn get(who: &Who, env: &Env) -> Result<Response, ApiError> {
    let db = store::db(env)?;
    let row = store::get_for(&db, &who.job_id, &who.account_id, &who.mode)
        .await?
        .ok_or_else(|| ApiError::of(&errors::NOT_FOUND))?;
    edge::json(200, &model::view(&row, edge::now_ms()), "").map_err(edge::internal("response"))
}

async fn list(who: &Who, env: &Env) -> Result<Response, ApiError> {
    let db = store::db(env)?;
    let limit = who.limit.unwrap_or(20).clamp(1, 100);
    let rows = store::list(
        &db,
        &who.account_id,
        &who.mode,
        who.before.unwrap_or(i64::MAX),
        limit,
    )
    .await?;
    let now = edge::now_ms();
    let next = (rows.len() as i64 == limit)
        .then(|| rows.last().map(|r| r.created_at))
        .flatten();
    let body = json!({
        "jobs": rows.iter().map(|r| model::view(r, now)).collect::<Vec<_>>(),
        "next_before": next,
    });
    edge::json(200, &body, "").map_err(edge::internal("response"))
}

async fn cancel(who: &Who, env: &Env) -> Result<Response, ApiError> {
    let db = store::db(env)?;
    let row = store::get_for(&db, &who.job_id, &who.account_id, &who.mode)
        .await?
        .ok_or_else(|| ApiError::of(&errors::NOT_FOUND))?;
    let now = edge::now_ms();
    if row.status() != Status::Queued || !store::cancel(&db, &row.id, now).await? {
        return Err(ApiError::of(&errors::NOT_CANCELLABLE));
    }
    billing::release(env, &row).await;
    billing::emit(env, &row, 499, Some("jobs.cancelled"), now).await;
    edge::log(
        DOMAIN,
        "cancelled",
        json!({ "job_id": row.id, "request_id": row.request_id }),
    );
    let row = store::get(&db, &row.id).await?.unwrap_or(row);
    edge::json(200, &model::view(&row, now), "").map_err(edge::internal("response"))
}

/// The result file, streamed from R2.
async fn result(who: &Who, env: &Env) -> Result<Response, ApiError> {
    let db = store::db(env)?;
    let row = store::get_for(&db, &who.job_id, &who.account_id, &who.mode)
        .await?
        .ok_or_else(|| ApiError::of(&errors::NOT_FOUND))?;
    if row.status() != Status::Succeeded {
        return Err(ApiError::of(&errors::RESULT_NOT_READY));
    }
    let key = row.result_key.clone().unwrap_or_default();
    if edge::now_ms() >= row.expires_at {
        return Err(ApiError::of(&errors::RESULT_EXPIRED));
    }
    let bucket = env
        .bucket("RESULTS")
        .map_err(edge::internal("r2 binding RESULTS"))?;
    let obj = bucket
        .get(key)
        .execute()
        .await
        .map_err(edge::internal("r2 get"))?
        .ok_or_else(|| ApiError::of(&errors::RESULT_EXPIRED))?;
    let body = obj
        .body()
        .ok_or_else(|| ApiError::internal("r2 object has no body"))?;
    let res = Response::from_body(body.response_body().map_err(edge::internal("r2 body"))?)
        .map_err(edge::internal("response"))?;
    let h = res.headers();
    h.set(
        "Content-Type",
        row.result_type
            .as_deref()
            .unwrap_or("application/octet-stream"),
    )
    .map_err(edge::internal("header"))?;
    h.set("Cache-Control", "private, no-store")
        .map_err(edge::internal("header"))?;
    h.set(
        "Content-Disposition",
        &format!("attachment; filename=\"{}.{}\"", row.id, extension(&row)),
    )
    .map_err(edge::internal("header"))?;
    Ok(res)
}

fn extension(row: &model::Row) -> &str {
    row.result_key
        .as_deref()
        .and_then(|k| k.rsplit_once('.').map(|(_, e)| e))
        .unwrap_or("bin")
}

fn query(req: &Request, name: &str) -> Option<String> {
    req.url()
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

/// `PUT /internal/uploads?account=&mode=`: the body is streamed into R2. The
/// gateway signs the method, path and query (not the body, which is not buffered).
async fn upload(req: &mut Request, env: &Env) -> Result<Response, ApiError> {
    edge::require_internal(req, env)?;
    let account = query(req, "account").ok_or_else(|| ApiError::invalid("account", "missing"))?;
    let mode = query(req, "mode").ok_or_else(|| ApiError::invalid("mode", "missing"))?;
    let declared = req
        .headers()
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|l| l.parse::<u64>().ok())
        .ok_or_else(|| ApiError::of(&errors::UPLOAD_LENGTH_REQUIRED))?;
    if declared > flow::MAX_UPLOAD_BYTES {
        return Err(ApiError::of(&errors::UPLOAD_TOO_LARGE));
    }
    let held = store::held_upload_bytes(&store::db(env)?, &account, &mode, edge::now_ms()).await?;
    if !flow::upload_room(held, declared) {
        return Err(ApiError::of(&errors::UPLOAD_QUOTA).with("retry_after_s", 3600));
    }
    let id = run::new_id("upl")?;
    let key = flow::upload_key(&account, &id);
    let bucket = env
        .bucket("RESULTS")
        .map_err(edge::internal("r2 binding RESULTS"))?;
    let stream = req.stream().map_err(edge::internal("request body"))?;
    let (size, rows) = r2::store_stream(&bucket, &key, stream, flow::MAX_UPLOAD_BYTES).await?;
    if size != declared {
        let _ = bucket.delete(key).await;
        return Err(ApiError::new(
            &codes::INVALID_INPUT,
            "The upload is shorter than its Content-Length.",
        ));
    }
    let now = edge::now_ms();
    let expires = now + flow::UPLOAD_TTL_MS;
    store::insert_upload(
        &store::db(env)?,
        &id,
        &account,
        &mode,
        &key,
        (size as i64, rows),
        now,
    )
    .await?;
    edge::log(
        DOMAIN,
        "uploaded",
        json!({ "upload_id": id, "bytes": size, "account_id": account }),
    );
    let body =
        json!({ "upload_id": id, "bytes": size, "rows": rows, "expires_at": rfc3339(expires) });
    edge::json(201, &body, "").map_err(edge::internal("response"))
}

async fn route(req: &mut Request, env: &Env, rid: &str) -> Result<Response, ApiError> {
    let path = req.path();
    match (req.method(), path.as_str()) {
        (Method::Get, "/health") => {
            let body =
                json!({ "ok": true, "domain": DOMAIN, "version": fnchain_shared_core::VERSION });
            edge::json(200, &body, rid).map_err(edge::internal("response"))
        }
        (Method::Post, "/internal/jobs/submit") => submit::handle(req, env, rid).await,
        (Method::Put, "/internal/uploads") => upload(req, env).await,
        (
            Method::Post,
            p @ ("/internal/jobs/get"
            | "/internal/jobs/list"
            | "/internal/jobs/cancel"
            | "/internal/jobs/result"),
        ) => {
            let who: Who = edge::read_internal_json(req, env, edge::MAX_SMALL_BODY).await?;
            match p {
                "/internal/jobs/get" => get(&who, env).await,
                "/internal/jobs/list" => list(&who, env).await,
                "/internal/jobs/cancel" => cancel(&who, env).await,
                _ => result(&who, env).await,
            }
        }
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _: Context) -> worker::Result<Response> {
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let result = match edge::check_environment(&env) {
        Ok(()) => route(&mut req, &env, &rid).await,
        Err(e) => Err(e),
    };
    let (status, code) = match &result {
        Ok(r) => (r.status_code(), None),
        Err(e) => (e.status(), Some(e.code())),
    };
    edge::log(
        DOMAIN,
        "request",
        json!({ "path": edge::loggable_path(&req.path()), "status": status, "code": code, "request_id": rid,
            "latency_ms": edge::now_ms() - started }),
    );
    edge::respond(result, DOMAIN, &rid)
}

/// One job per invocation (`max_batch_size = 1`), so a long job does not hold others back.
#[event(queue)]
async fn queue(batch: MessageBatch<QueueMsg>, env: Env, _: Context) -> worker::Result<()> {
    for msg in batch.messages()? {
        match run::consume(&env, &msg.body().job_id).await {
            run::Next::Ack => msg.ack(),
            run::Next::RetryIn(s) => msg.retry_with_options(
                &QueueRetryOptionsBuilder::new()
                    .with_delay_seconds(s)
                    .build(),
            ),
        }
    }
    Ok(())
}
