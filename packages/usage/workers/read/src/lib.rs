//! `snapfzz-usage-read`: dashboard usage for the signed-in account (console-api.md §5).
//! The session or CLI token is resolved by the auth Worker (`POST /internal/principal`);
//! the account id always comes from that answer, never from the request.

use serde_json::{Value, json};
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_edge::{self as edge, InternalCall};
use snapfzz_usage_core as usage;
use worker::{Context, Env, Method, Request, Response, event};

pub const DOMAIN: &str = "usage";

/// The signed-in account id, through the auth Worker. Reads, so a CLI
/// `console` token is accepted as well as a website session (ADR-036).
async fn account_id(req: &Request, env: &Env) -> Result<String, ApiError> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    let reply = edge::call(
        env,
        InternalCall {
            binding: "AUTH",
            method: Method::Post,
            path: "/internal/principal".into(),
            body: None,
            headers: vec![("Authorization", format!("Bearer {token}"))],
        },
    )
    .await?;
    if let Some(e) = snapfzz_security_core::errors::forwarded(&reply.body) {
        return Err(e);
    }
    let reply = reply.into_result()?;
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

/// Run a statement the core built.
async fn run<T: serde::de::DeserializeOwned>(
    db: &worker::D1Database,
    sql: &usage::logs::Sql,
) -> Result<Vec<T>, ApiError> {
    use usage::logs::Arg;
    let params: Vec<edge::d1::P<'_>> = sql
        .args
        .iter()
        .map(|a| match a {
            Arg::S(s) => edge::d1::P::S(s),
            Arg::I(i) => edge::d1::P::I(*i),
        })
        .collect();
    edge::d1::all(db, &sql.text, &params).await
}

fn params(req: &Request) -> Vec<(String, String)> {
    req.url()
        .map(|u| {
            u.query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// `GET /v1/logs` (ADR-031): one page of the account's calls, the total and
/// the facet counts, all under the same filters. Eight reads sent together.
async fn logs(req: &Request, env: &Env) -> Result<Value, ApiError> {
    use usage::logs::{self, Facet, FacetRow, LogRow};
    let query = logs::LogQuery::parse(&params(req))?;
    let account = account_id(req, env).await?;
    let db = env.d1("CORE").map_err(edge::internal("d1 binding CORE"))?;
    let now = edge::now_ms();
    let facet = |f: Facet| {
        let db = &db;
        let sql = query.facet_sql(f, &account, now);
        async move { Ok::<_, ApiError>((f, run::<FacetRow>(db, &sql).await?)) }
    };
    let rows_sql = query.rows_sql(&account, now);
    let count_sql = query.count_sql(&account, now);
    let retention_sql = logs::retention_sql(&account, now);
    let (rows, total, facets, window) = futures::try_join!(
        run::<LogRow>(&db, &rows_sql),
        run::<TotalRow>(&db, &count_sql),
        futures::future::try_join_all(Facet::ALL.map(facet)),
        run::<WindowRow>(&db, &retention_sql),
    )?;
    let (rows, next) = logs::page(rows, &query);
    let total = total.first().map_or(0, |t| t.count);
    let days = window.first().and_then(|w| w.days).unwrap_or(
        snapfzz_shared_core::pricing::Pricing::get()
            .logs
            .base_retention_days,
    );
    Ok(logs::list_json(&rows, next, total, &facets, days))
}

#[derive(serde::Deserialize)]
struct WindowRow {
    days: Option<i64>,
}

#[derive(serde::Deserialize)]
struct TotalRow {
    count: i64,
}

/// `GET /v1/logs/{request_id}`: the index row (checked against the session's
/// account first), joined with the stored request and response from R2.
async fn log_detail(req: &Request, env: &Env, request_id: &str) -> Result<Value, ApiError> {
    use usage::logs::{self, LogRow};
    if !usage::audit::valid_request_id(request_id) {
        return Err(ApiError::of(&usage::errors::LOG_NOT_FOUND));
    }
    let account = account_id(req, env).await?;
    let db = env.d1("CORE").map_err(edge::internal("d1 binding CORE"))?;
    let rows: Vec<LogRow> =
        run(&db, &logs::detail_sql(&account, request_id, edge::now_ms())).await?;
    let row = rows
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::of(&usage::errors::LOG_NOT_FOUND))?;
    if row.has_exchange == 0 {
        return Ok(logs::detail_json(&row, None));
    }
    // The key is made from the verified row, never from the request path alone.
    let key = usage::audit::key(&account, row.ts, &row.request_id);
    let bucket = env
        .bucket("RAW")
        .map_err(edge::internal("r2 binding RAW"))?;
    let object = bucket
        .get(&key)
        .execute()
        .await
        .map_err(edge::internal("r2 get"))?;
    let text = match object.as_ref().and_then(|o| o.body()) {
        Some(body) => body.text().await.map_err(edge::internal("r2 body"))?,
        None => return Err(ApiError::of(&usage::errors::LOG_EXPIRED)),
    };
    let stored: Value = serde_json::from_str(&text).map_err(edge::internal("audit json"))?;
    let stored = usage::audit::public(stored);
    Ok(logs::detail_json(&row, Some(&stored)))
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    // First: the edge guard (ADR-033).
    if let Some(res) =
        snapfzz_security_edge::guard(&req, &env, &ctx, snapfzz_security_edge::Surface::Usage).await
    {
        return Ok(res);
    }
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
        (Method::Get, "/v1/logs") => out(logs(req, env).await?),
        (Method::Get, p) if p.starts_with("/v1/logs/") => {
            out(log_detail(req, env, &p["/v1/logs/".len()..]).await?)
        }
        (Method::Get, "/health") => {
            out(json!({ "ok": true, "version": snapfzz_shared_core::VERSION }))
        }
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}
