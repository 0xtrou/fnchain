//! `snapfzz-feedback-feedback` (ADR-026, internal-contracts §6): the one-time
//! feedback URL, the account's own reports, and an internal list for the team.

mod tickets;

use serde_json::{Value, json};
use snapfzz_feedback_core::{DOMAIN, NewReport, ReportRow, Submission};
use snapfzz_shared_core::{ApiError, codes, ids};
use snapfzz_shared_edge as edge;
use worker::{Context, Env, Method, Request, Response, event};

const COLS: &str = "id, request_id, account_id, api_id, api_version, status, kind, message, expected, agent, created_at";

fn db(env: &Env) -> Result<worker::D1Database, ApiError> {
    env.d1("CORE").map_err(edge::internal("d1 binding CORE"))
}

/// `POST /v1/feedback/{token}`: the token is the credential. One report per
/// request: the unique `request_id` makes a second submit a no-op.
async fn submit(req: &mut Request, env: &Env, token: &str) -> Result<Value, ApiError> {
    let secret = edge::secret(env, "FEEDBACK_SECRET")?;
    let body: Submission = edge::read_small_json(req).await?;
    let r: NewReport = snapfzz_feedback_core::prepare(&secret, token, &body, edge::now_ms())?;
    let id = ids::id("fbk", &edge::random::<16>()?);
    // A new report is a ticket with one message: its list columns start from that message.
    let preview = snapfzz_feedback_core::tickets::preview(&r.message);
    let changed = edge::d1::run(
        &db(env)?,
        &format!(
            "INSERT INTO feedback ({COLS}, last_message_at, updated_at, last_preview) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?11, ?12) \
             ON CONFLICT(request_id) DO NOTHING"
        ),
        &[
            (&id).into(),
            (&r.request_id).into(),
            (!r.account_id.is_empty())
                .then_some(r.account_id.as_str())
                .into(),
            (!r.api_id.is_empty()).then_some(r.api_id.as_str()).into(),
            i64::from(r.api_version).into(),
            i64::from(r.status).into(),
            r.kind.as_str().into(),
            (&r.message).into(),
            r.expected.as_deref().into(),
            r.agent.as_deref().into(),
            r.created_at.into(),
            (&preview).into(),
        ],
    )
    .await?;
    if changed == 0 {
        return Err(ApiError::of(
            &snapfzz_feedback_core::errors::ALREADY_SUBMITTED,
        ));
    }
    edge::log(
        DOMAIN,
        "submitted",
        json!({ "feedback_id": id, "request_id": r.request_id, "api": r.api_id,
                "kind": r.kind.as_str() }),
    );
    Ok(json!({ "id": id }))
}

fn query_param(req: &Request, name: &str) -> Option<String> {
    req.url()
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

async fn list(
    env: &Env,
    account: Option<&str>,
    limit: i64,
    before: Option<i64>,
) -> Result<Value, ApiError> {
    let before = before.unwrap_or(i64::MAX);
    let rows: Vec<ReportRow> = match account {
        Some(a) => {
            edge::d1::all(
                &db(env)?,
                &format!(
                    "SELECT {COLS} FROM feedback WHERE account_id = ?1 AND created_at < ?2 \
                     ORDER BY created_at DESC, id DESC LIMIT ?3"
                ),
                &[a.into(), before.into(), limit.into()],
            )
            .await?
        }
        None => {
            edge::d1::all(
                &db(env)?,
                &format!(
                    "SELECT {COLS} FROM feedback WHERE created_at < ?1 \
                     ORDER BY created_at DESC, id DESC LIMIT ?2"
                ),
                &[before.into(), limit.into()],
            )
            .await?
        }
    };
    let next = (rows.len() as i64 == limit)
        .then(|| rows.last().map(|r| r.created_at))
        .flatten();
    Ok(json!({
        "reports": rows.iter().map(ReportRow::to_json).collect::<Vec<_>>(),
        "next_before": next,
    }))
}

/// The signed-in account, checked through identity (never trusted from the
/// token alone, so signing out takes effect at once).
async fn session_account_id(req: &Request, env: &Env) -> Result<String, ApiError> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    let reply = edge::call(
        env,
        edge::InternalCall {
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
    let body = reply.into_result()?;
    body.pointer("/account/id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))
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
    // The path holds the token, so it is not logged.
    edge::log(
        DOMAIN,
        "request",
        json!({ "method": method.to_string(), "status": status, "code": code,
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
    let paging = |req: &Request| {
        (
            snapfzz_feedback_core::page_limit(query_param(req, "limit").as_deref()),
            query_param(req, "before").and_then(|b| b.parse::<i64>().ok()),
        )
    };
    match (method, parts.as_slice()) {
        (Method::Post, ["v1", "feedback", token]) => out(201, submit(req, env, token).await?),
        (Method::Get, ["v1", "feedback"]) => {
            let account = session_account_id(req, env).await?;
            let (limit, before) = paging(req);
            out(200, list(env, Some(&account), limit, before).await?)
        }
        (Method::Get, ["v1", "feedback", "tickets"]) => {
            let account = session_account_id(req, env).await?;
            out(200, tickets::list(req, env, &account).await?)
        }
        (Method::Get, ["v1", "feedback", "tickets", id]) => {
            let account = session_account_id(req, env).await?;
            out(200, tickets::get(env, id, Some(&account)).await?)
        }
        (Method::Post, ["v1", "feedback", "tickets", id, "messages"]) => {
            let account = session_account_id(req, env).await?;
            out(201, tickets::account_reply(req, env, id, &account).await?)
        }
        (Method::Post, ["v1", "feedback", "tickets", id, "status"]) => {
            let account = session_account_id(req, env).await?;
            out(200, tickets::account_status(req, env, id, &account).await?)
        }
        (Method::Post, ["v1", "feedback", "tickets", id, "read"]) => {
            let account = session_account_id(req, env).await?;
            out(200, tickets::mark_read(env, id, &account).await?)
        }
        (Method::Get, ["v1", "admin", "feedback", "tickets"]) => {
            out(200, tickets::admin_list(req, env).await?)
        }
        (Method::Get, ["v1", "admin", "feedback", "tickets", id]) => {
            tickets::require_admin(req, env)?;
            out(200, tickets::get(env, id, None).await?)
        }
        (Method::Post, ["v1", "admin", "feedback", "tickets", id, "messages"]) => {
            out(201, tickets::team_reply(req, env, id).await?)
        }
        (Method::Post, ["v1", "admin", "feedback", "tickets", id, "close"]) => {
            out(200, tickets::team_close(req, env, id).await?)
        }
        (Method::Get, ["internal", "feedback"]) => {
            edge::require_internal(req, env)?;
            let (limit, before) = paging(req);
            out(200, list(env, None, limit, before).await?)
        }
        (Method::Get, ["health"]) => out(
            200,
            json!({ "ok": true, "domain": DOMAIN, "version": snapfzz_shared_core::VERSION }),
        ),
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}
