//! `snapfzz-usage-read`: dashboard usage for the signed-in account (console-api.md §5).
//! The session is resolved by the auth Worker (`POST /internal/sessions/verify`);
//! the account id always comes from that answer, never from the request.

use serde_json::{Value, json};
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_edge::{self as edge, InternalCall};
use snapfzz_usage_core as usage;
use worker::{Context, Env, Method, Request, Response, event};

pub const DOMAIN: &str = "usage";

/// The signed-in account id, through the auth Worker.
async fn account_id(req: &Request, env: &Env) -> Result<String, ApiError> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    let reply = edge::call(
        env,
        InternalCall {
            binding: "AUTH",
            method: Method::Post,
            path: "/internal/sessions/verify".into(),
            body: None,
            headers: vec![("Authorization", format!("Bearer {token}"))],
        },
    )
    .await?
    .into_result()?;
    reply
        .pointer("/account/id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))
}

fn query(req: &Request, name: &str) -> Option<String> {
    let url = req.url().ok()?;
    url.query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.to_string())
}

fn range(req: &Request) -> Result<usage::Range, ApiError> {
    usage::Range::parse(
        query(req, "days").as_deref(),
        query(req, "limit").as_deref(),
        query(req, "mode").as_deref(),
    )
}

async fn usage_summary(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let range = range(req)?;
    let account = account_id(req, env).await?;
    let db = env.d1("CORE").map_err(edge::internal("d1 binding CORE"))?;
    let now = edge::now_ms();
    let since = range.since_ms(now);
    let mode = range.mode.as_str();
    let args = [account.as_str().into(), mode.into(), since.into()];
    // Three reads of the same index range, sent together instead of one after another.
    let (days, by_api, by_key): (
        Vec<usage::DayRow>,
        Vec<usage::GroupRow>,
        Vec<usage::GroupRow>,
    ) = futures::try_join!(
        edge::d1::all(
            &db,
            "SELECT CAST(minute / 86400000 AS INTEGER) AS day, SUM(calls) AS calls, SUM(errors) AS errors, SUM(credits) AS credits \
                 FROM usage_minute WHERE account_id = ?1 AND mode = ?2 AND minute >= ?3 GROUP BY day",
            &args,
        ),
        edge::d1::all(
            &db,
            "SELECT api_id AS id, SUM(calls) AS calls, SUM(credits) AS credits FROM usage_minute \
                 WHERE account_id = ?1 AND mode = ?2 AND minute >= ?3 GROUP BY api_id",
            &args,
        ),
        edge::d1::all(
            &db,
            "SELECT key_id AS id, SUM(calls) AS calls, SUM(credits) AS credits FROM usage_minute \
                 WHERE account_id = ?1 AND mode = ?2 AND minute >= ?3 GROUP BY key_id",
            &args,
        ),
    )?;
    Ok(usage::summary(&range, now, &days, &by_api, &by_key))
}

async fn recent_calls(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let range = range(req)?;
    let account = account_id(req, env).await?;
    let db = env.d1("CORE").map_err(edge::internal("d1 binding CORE"))?;
    let rows: Vec<usage::RecentRow> = edge::d1::all(
        &db,
        "SELECT ts, event_id AS request_id, api_id, key_id, status, credits, latency_ms FROM usage_call \
         WHERE account_id = ?1 AND mode = ?2 ORDER BY ts DESC, event_id DESC LIMIT ?3",
        &[account.as_str().into(), range.mode.as_str().into(), range.limit.into()],
    )
    .await?;
    Ok(usage::recent(&rows))
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> worker::Result<Response> {
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let path = req.path();
    let result = match edge::check_environment(&env) {
        Ok(()) => route(&req, &env, &path, &rid).await,
        Err(e) => Err(e),
    };
    let (status, code) = match &result {
        Ok(r) => (r.status_code(), None),
        Err(e) => (e.status(), Some(e.code())),
    };
    edge::log(
        DOMAIN,
        "request",
        json!({ "method": req.method().to_string(), "path": path, "status": status, "code": code,
            "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    edge::respond(result, DOMAIN, &rid)
}

async fn route(req: &Request, env: &Env, path: &str, rid: &str) -> Result<Response, ApiError> {
    let out = |v: Value| edge::json(200, &v, rid).map_err(edge::internal("response"));
    match (req.method(), path.trim_end_matches('/')) {
        (Method::Get, "/v1/usage") => out(usage_summary(req, env).await?),
        (Method::Get, "/v1/usage/calls") => out(recent_calls(req, env).await?),
        (Method::Get, "/health") => {
            out(json!({ "ok": true, "version": snapfzz_shared_core::VERSION }))
        }
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}
