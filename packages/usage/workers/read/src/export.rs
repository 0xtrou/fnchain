//! `GET /v1/logs/export`: the account's year of logs as NDJSON (DEC-066).
//!
//! The objects under `{account_id}/` in R2 are listed a page at a time and sent
//! one by one, so memory holds one page of keys and one object (at most about
//! 110 KB), far below the 128 MB limit however long the year was.

use fnchain_shared_core::{ApiError, time};
use fnchain_shared_edge::{self as edge, InternalCall};
use fnchain_usage_core::{audit, errors, export};
use futures::stream;
use serde_json::Value;
use std::collections::VecDeque;
use worker::{Bucket, Env, Method, Response};

/// Whether the account has the benefit `logs_export` now, from billing.
async fn allowed(env: &Env, account: &str) -> Result<bool, ApiError> {
    let reply = edge::call(
        env,
        InternalCall {
            binding: "BILLING",
            method: Method::Get,
            path: format!("/internal/perks/{account}"),
            body: None,
            headers: vec![],
        },
    )
    .await?
    .into_result()?;
    Ok(reply.get("logs_export").and_then(Value::as_bool) == Some(true))
}

struct Walk {
    bucket: Bucket,
    prefix: String,
    cursor: Option<String>,
    keys: VecDeque<String>,
    listed_all: bool,
    failed: bool,
}

/// The next line of the file, or `None` at the end. An unreadable listing ends
/// the stream with an error; an object that is gone or damaged is skipped.
async fn next(mut w: Walk) -> Option<(worker::Result<Vec<u8>>, Walk)> {
    loop {
        if w.failed {
            return None;
        }
        let Some(key) = w.keys.pop_front() else {
            if w.listed_all {
                return None;
            }
            let mut list = w.bucket.list().prefix(w.prefix.clone()).limit(export::PAGE);
            if let Some(c) = w.cursor.take() {
                list = list.cursor(c);
            }
            match list.execute().await {
                Ok(page) => {
                    w.keys = page.objects().iter().map(|o| o.key()).collect();
                    w.listed_all = !page.truncated();
                    w.cursor = page.cursor();
                }
                Err(e) => {
                    w.failed = true;
                    return Some((Err(e), w));
                }
            }
            continue;
        };
        let text = match w.bucket.get(&key).execute().await {
            Ok(Some(o)) => match o.body() {
                Some(b) => b.text().await.ok(),
                None => None,
            },
            _ => None,
        };
        if let Some(line) = text.as_deref().and_then(export::line) {
            return Some((Ok(line), w));
        }
    }
}

pub async fn run(env: &Env, account: &str, rid: &str) -> Result<Response, ApiError> {
    let prefix = audit::account_prefix(account)
        .ok_or_else(|| ApiError::internal("account id is not safe as an R2 prefix"))?;
    if !allowed(env, account).await? {
        return Err(ApiError::of(&errors::LOGS_EXPORT_NOT_INCLUDED));
    }
    let bucket = env
        .bucket("RAW")
        .map_err(edge::internal("r2 binding RAW"))?;
    let walk = Walk {
        bucket,
        prefix,
        cursor: None,
        keys: VecDeque::new(),
        listed_all: false,
        failed: false,
    };
    let mut res = Response::from_stream(stream::unfold(walk, next))
        .map_err(edge::internal("export stream"))?;
    let day = time::rfc3339(edge::now_ms());
    let h = res.headers_mut();
    let set =
        |h: &mut worker::Headers, k: &str, v: &str| h.set(k, v).map_err(edge::internal("header"));
    set(h, "Content-Type", export::CONTENT_TYPE)?;
    set(
        h,
        "Content-Disposition",
        &format!(
            "attachment; filename=\"{}\"",
            export::file_name(&day[0..10])
        ),
    )?;
    set(h, "Cache-Control", "no-store")?;
    set(h, "X-Request-Id", rid)?;
    Ok(res)
}
