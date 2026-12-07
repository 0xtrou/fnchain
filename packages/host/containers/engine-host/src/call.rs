//! `POST /internal/call`: the contract of a Worker's `/internal/call` (ADR-027), answered natively.
//!
//! The gateway (through a chain Worker) sends the signed JSON input with `X-Snapfzz-Api-Id` and
//! `X-Snapfzz-Api-Version`; the answer is the output with `X-Api-Version: <id>@<semver>`, or an
//! error in the FR-GW-5 shape with the status of its code.

use crate::native::{HostTools, NativeRpc, now_ms};
use crate::pool::Missed;
use crate::{Config, Reply, Request};
use serde_json::{Value, json};
use snapfzz_shared_core::catalog::parse_major;
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_engine::Ctx;
use std::rc::Rc;

pub const API_ID: &str = "X-Snapfzz-Api-Id";
pub const API_MAJOR: &str = "X-Snapfzz-Api-Version";

/// The platform headers every JSON answer carries.
pub fn json_headers(request_id: &str) -> Vec<(String, String)> {
    vec![
        ("content-type".into(), "application/json".into()),
        ("X-Request-Id".into(), request_id.into()),
        (
            "X-Snapfzz-Version".into(),
            snapfzz_shared_core::VERSION.into(),
        ),
        ("Cache-Control".into(), "no-store".into()),
    ]
}

/// An error answer in the FR-GW-5 shape, with `Retry-After` when the error asks for it.
pub fn error_reply(err: &ApiError, request_id: &str) -> Reply {
    if err.hides_detail() {
        crate::log(
            "error_detail",
            json!({ "code": err.code(), "message": err.message, "request_id": request_id }),
        );
    }
    let mut headers = json_headers(request_id);
    if let Some(s) = err.extra.get("retry_after_s").and_then(Value::as_i64) {
        headers.push(("Retry-After".into(), s.to_string()));
    }
    Reply::json(err.status(), headers, &err.to_json(Some(request_id)))
}

/// The context a handler runs with on the host: the node resolver and the toolchain.
pub fn ctx(cfg: &Config, request_id: &str) -> Ctx {
    Ctx::new(request_id, Rc::new(NativeRpc)).with_tools(Rc::new(HostTools {
        origin: cfg.toolchain_origin.clone(),
        secret: cfg.secret.clone(),
    }))
}

/// Check the signature, then run the API on the pool within the call's time limit.
pub fn handle(cfg: &Config, req: &Request, request_id: &str) -> Reply {
    let started = now_ms();
    let api_id = req.header(API_ID);
    let result = req
        .check_signature(cfg, &req.body)
        .and_then(|()| bounded(cfg, req, request_id));
    let (status, code) = match &result {
        Ok((status, _, _)) => (*status, None),
        Err(e) => (e.status(), Some(e.code())),
    };
    crate::log(
        "call",
        json!({ "api": api_id, "status": status, "code": code, "request_id": request_id, "latency_ms": now_ms() - started }),
    );
    match result {
        Ok((status, tag, out)) => {
            let mut headers = json_headers(request_id);
            headers.push(("X-Api-Version".into(), tag));
            Reply::json(status, headers, &out)
        }
        Err(e) => error_reply(&e, request_id),
    }
}

type Answer = Result<(u16, String, Value), ApiError>;

/// [`run`] on the call pool, answering `upstream_unavailable` when the pool is full or the call
/// passes `limits.call_timeout` (ADR-047). A failed call costs no credits.
fn bounded(cfg: &Config, req: &Request, request_id: &str) -> Answer {
    let deadline = std::time::Instant::now() + cfg.limits.call_timeout;
    let (c, r, id) = (cfg.clone(), req.clone(), request_id.to_string());
    match crate::pool::shared(cfg.threads).run(deadline, move || run(&c, &r, &id)) {
        Ok(answer) => answer,
        Err(missed) => {
            let why = match missed {
                Missed::Busy => "busy",
                Missed::TimedOut => "timeout",
                Missed::Failed => return Err(ApiError::internal("the call panicked")),
            };
            crate::log(
                "call_not_answered",
                json!({ "api": req.header(API_ID), "reason": why, "request_id": request_id }),
            );
            Err(ApiError::new(
                &codes::UPSTREAM_UNAVAILABLE,
                "The engine host is busy or the call took too long.",
            ))
        }
    }
}

fn run(cfg: &Config, req: &Request, request_id: &str) -> Answer {
    let input: Value = serde_json::from_slice(&req.body)?;
    let id = req
        .header(API_ID)
        .ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))?;
    let major = req
        .header(API_MAJOR)
        .as_deref()
        .and_then(parse_major)
        .ok_or_else(|| ApiError::of(&codes::INVALID_VERSION))?;
    let engines = crate::engines();
    let engine = engines
        .iter()
        .find(|e| e.get(&id, major).is_some())
        .or_else(|| {
            engines
                .iter()
                .find(|e| e.apis().any(|a| a.tag().starts_with(&format!("{id}@"))))
        })
        .or_else(|| engines.first())
        .ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))?;
    let ctx = ctx(cfg, request_id)
        .with_white_label(req.header("X-Snapfzz-White-Label").as_deref() == Some("1"));
    let (out, api) = futures::executor::block_on(engine.dispatch(&id, major, input, ctx))?;
    Ok((200, api.tag(), out))
}

/// `POST /internal/jobs/validate`: the plan of a job input, `{units, uploads}`, without running it.
pub fn validate(cfg: &Config, req: &Request, request_id: &str) -> Reply {
    match plan(cfg, req) {
        Ok(out) => Reply::json(200, json_headers(request_id), &out),
        Err(e) => error_reply(&e, request_id),
    }
}

fn plan(cfg: &Config, req: &Request) -> Result<Value, ApiError> {
    req.check_signature(cfg, &req.body)?;
    let input: Value = serde_json::from_slice(&req.body)?;
    let id = req
        .header(API_ID)
        .ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))?;
    let major = req
        .header(API_MAJOR)
        .as_deref()
        .and_then(parse_major)
        .ok_or_else(|| ApiError::of(&codes::INVALID_VERSION))?;
    let engines = crate::engines();
    let api = engines
        .iter()
        .find_map(|e| e.get(&id, major))
        .filter(|a| a.is_job())
        .ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))?;
    let plan = api.job_validate(&input)?;
    Ok(json!({ "units": plan.units, "uploads": plan.uploads, "tag": api.tag() }))
}
