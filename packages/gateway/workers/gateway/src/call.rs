//! The request lifecycle up to the domain Worker's answer
//! (phase-0-technical-design §3): route, auth, version, price, reserve, forward.
//! Settling and the response are in `lib.rs`.

use crate::account::{self, Reserved};
use crate::keys;
use fnchain_gateway_core::{
    CallPlan, JOB_HOLD_MS, KeyInfo, ReserveReply, ReserveRequest, meta, plan,
};
use fnchain_jobs_core::model::Submit;
use fnchain_shared_core::catalog::Catalog;
use fnchain_shared_core::error::RemoteError;
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::{ApiError, codes, time};
use fnchain_shared_edge::{self as edge, InternalCall};
use futures::future::{Either, select};
use serde_json::{Map, Value};
use std::time::Duration;
use worker::{Delay, Env, Method, Request};

/// What is known about the request as it moves through the lifecycle. The
/// response, the settlement and the raw event are all built from it.
#[derive(Default)]
pub struct Trace {
    pub api_id: String,
    pub api_version: u32,
    pub tier: String,
    pub list_credits: i64,
    pub account: Option<KeyInfo>,
    pub reservation: Option<ReserveReply>,
    pub deprecation: Option<(String, Option<String>)>,
    /// Status of the domain Worker's answer; `None` when it never answered.
    pub upstream_status: Option<u16>,
    /// The request carried a valid internal signature, which covers its body.
    /// Only then is `X-Fnchain-Channel` believed (the MCP Worker sets it).
    pub internal_signed: bool,
    /// The request body as it came in, for the audit record (ADR-031). Empty
    /// when the request failed before its body was read.
    pub request_body: Vec<u8>,
    /// A job was accepted (`202`): its credits stay held and the jobs Worker settles
    /// them and sends the raw event when the job ends (ADR-007).
    pub deferred: bool,
}

/// A failed request: status and a FR-GW-5 body, from us or passed through.
pub struct Failure {
    pub status: u16,
    pub body: Value,
    /// Detail for the log when the client was given a generic message.
    pub detail: Option<String>,
}

impl From<ApiError> for Failure {
    fn from(e: ApiError) -> Self {
        Failure {
            status: e.status(),
            body: e.to_json(None),
            detail: e
                .hides_detail()
                .then(|| format!("{}: {}", e.code(), e.message)),
        }
    }
}

impl Failure {
    /// An error body from the AccountDO or a domain Worker, kept as sent so
    /// domain codes (`evm.invalid_hex`) and extras (`pay_url`) survive. A
    /// non-2xx answer without an error body is `upstream_unavailable`.
    fn remote(status: u16, body: Value) -> Failure {
        match well_formed(status, &body) {
            Some(body) => Failure {
                status,
                body,
                detail: None,
            },
            None => ApiError::upstream(format!(
                "upstream answered {status} without a well-formed error body"
            ))
            .into(),
        }
    }
}

/// Largest error body passed through. Ours are a few hundred bytes.
const MAX_ERROR_BODY: usize = 8 * 1024;

/// An error body from one of our own Workers, or `None`. Only the FR-GW-5 shape
/// is passed through: a known `type` whose status matches, a registry-style
/// `code`, and a short `message`; anything else (an HTML page, a stack trace,
/// a body from a provider that slipped through) becomes `upstream_unavailable`.
/// `internal` and `upstream_unavailable` bodies get their generic message.
pub fn well_formed(status: u16, body: &Value) -> Option<Value> {
    if !(400..600).contains(&status) || body.to_string().len() > MAX_ERROR_BODY {
        return None;
    }
    let remote = RemoteError::parse(status, body.clone())?;
    let e = body.get("error")?.as_object()?;
    let code_ok = !remote.code.is_empty()
        && remote.code.len() <= 64
        && remote
            .code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
    let message_ok = e
        .get("message")
        .and_then(Value::as_str)
        .is_some_and(|m| m.len() <= 1_000);
    // A platform code may carry its own status (`body_too_large` is 413).
    let expected = codes::ALL
        .iter()
        .find(|d| d.code == remote.code)
        .map_or(remote.kind.status(), |d| d.status());
    if !code_ok || !message_ok || expected != status {
        return None;
    }
    let mut out = body.clone();
    if remote.code == codes::INTERNAL.code || remote.code == codes::UPSTREAM_UNAVAILABLE.code {
        let generic = if remote.code == codes::INTERNAL.code {
            fnchain_shared_core::error::PUBLIC_INTERNAL
        } else {
            fnchain_shared_core::error::PUBLIC_UPSTREAM
        };
        out.get_mut("error")?
            .as_object_mut()?
            .insert("message".into(), generic.into());
    }
    Some(out)
}

pub struct Success {
    pub status: u16,
    pub body: Value,
    /// `id@semver` from the domain Worker.
    pub api_version: Option<String>,
}

fn header(req: &Request, name: &str) -> Option<String> {
    req.headers().get(name).ok().flatten()
}

fn header_of(headers: &worker::Headers, name: &str) -> Option<String> {
    headers.get(name).ok().flatten()
}

/// The JSON input: the body for POST, the query string for GET. The body is
/// read once, capped, and the internal signature (which covers it) is checked.
async fn input(
    req: &mut Request,
    env: &Env,
    method: &str,
    t: &mut Trace,
) -> Result<Value, ApiError> {
    let raw = edge::read_body(req, edge::MAX_BODY).await?;
    t.internal_signed = edge::internal_signed(req, env, &raw);
    if method.eq_ignore_ascii_case("GET") {
        let mut m = Map::new();
        if let Ok(u) = req.url() {
            for (k, v) in u.query_pairs() {
                m.insert(k.into_owned(), Value::String(v.into_owned()));
            }
        }
        return Ok(Value::Object(m));
    }
    let parsed = edge::parse_json(&raw);
    t.request_body = raw;
    parsed
}

/// Forward to the domain Worker. A Worker that does not answer in time counts
/// as a failed call, like any other error.
async fn forward(
    env: &Env,
    plan: &CallPlan<'_>,
    rid: &str,
    input: Value,
    white_label: bool,
) -> Result<edge::InternalReply, ApiError> {
    let mut headers = vec![
        ("X-Fnchain-Api-Id", plan.api.id.clone()),
        ("X-Fnchain-Api-Version", plan.version.major.to_string()),
        ("X-Request-Id", rid.to_string()),
    ];
    if white_label {
        headers.push(("X-Fnchain-White-Label", "1".to_string()));
    }
    let call = edge::call(
        env,
        InternalCall {
            binding: &plan.binding,
            method: Method::Post,
            path: if plan.queued {
                "/internal/jobs/submit"
            } else {
                "/internal/call"
            }
            .into(),
            body: Some(input),
            headers,
        },
    );
    let limit_ms = edge::var(env, "UPSTREAM_TIMEOUT_MS")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(fnchain_gateway_core::UPSTREAM_TIMEOUT_MS);
    let timeout = Delay::from(Duration::from_millis(limit_ms));
    futures::pin_mut!(call, timeout);
    match select(call, timeout).await {
        Either::Left((reply, _)) => reply,
        Either::Right(_) => Err(ApiError::upstream(format!(
            "{} did not answer in {} ms",
            plan.api.id, limit_ms
        ))),
    }
}

/// Run the lifecycle. `t` is filled in as far as the request got, so the
/// caller can settle and report whatever happened.
pub async fn run(
    req: &mut Request,
    env: &Env,
    rid: &str,
    t: &mut Trace,
) -> Result<Success, Failure> {
    let method = req.method().to_string();
    let path = req.path();
    let matched = plan::route(Catalog::get(), &method, &path)?;
    t.api_id = matched.api.id.clone();
    t.tier = matched.api.credit_tier.clone();

    let who = keys::authenticate(req, env).await?;
    t.account = Some(who.clone());
    // A connection calls APIs only if the person granted it `apis`.
    who.require_scope("apis")?;

    let today = time::date(edge::now_ms());
    let wanted = header(req, "Fnchain-Version");
    let plan = plan::plan(matched, Pricing::get(), wanted.as_deref(), &today)?;
    t.api_version = plan.version.major;
    t.tier = plan.tier.to_string();
    t.list_credits = plan.list_credits;
    t.deprecation = meta::deprecation(plan.version);

    if env.service(&plan.binding).is_err() {
        return Err(ApiError::new(
            &codes::API_NOT_AVAILABLE,
            format!("{} is not deployed yet.", plan.api.id),
        )
        .into());
    }
    let body = input(req, env, matched.api.method(), t).await?;

    let reserve = ReserveRequest {
        request_id: rid.to_string(),
        api_id: plan.api.id.clone(),
        api_version: plan.version.major,
        key_id: who.key_id.clone(),
        list_credits: plan.list_credits,
        daily_limit_credits: who.daily_limit_credits,
        // A job holds its credits until it ends.
        hold_ms: plan.queued.then_some(JOB_HOLD_MS),
        no_free: false,
    };
    let held = account::reserve(env, &who, &reserve).await?;
    let white_label = match held {
        Reserved::Held(r) => {
            let on = r.white_label;
            t.reservation = Some(r);
            on
        }
        Reserved::Refused { status, mut body } => {
            who.redact_error(&mut body);
            return Err(Failure::remote(status, body));
        }
    };

    let body = match (&t.reservation, plan.queued) {
        (Some(reservation), true) => {
            let channel = fnchain_gateway_core::event::channel(
                header(req, "X-Fnchain-Channel").as_deref(),
                t.internal_signed,
            );
            let submit = Submit {
                account_id: who.account_id.clone(),
                mode: who.mode.as_str().to_string(),
                key_id: who.key_id.clone(),
                request_id: rid.to_string(),
                started_ms: edge::now_ms(),
                api_id: plan.api.id.clone(),
                api_version: plan.version.major,
                tier: plan.tier.to_string(),
                list_credits: plan.list_credits,
                channel: channel.as_str().to_string(),
                colo: req.cf().map(|c| c.colo()).unwrap_or_default(),
                idempotency_key: header(req, "Idempotency-Key"),
                reserve,
                reservation: reservation.clone(),
                input: body,
            };
            serde_json::to_value(&submit).map_err(|e| ApiError::internal(e.to_string()))?
        }
        _ => body,
    };
    let reply = match forward(env, &plan, rid, body, white_label).await {
        Ok(r) => r,
        Err(e) => return Err(e.into()),
    };
    t.upstream_status = Some(reply.status);
    if reply.ok() {
        let api_version = reply.headers.get("X-Api-Version").ok().flatten();
        if plan.queued && reply.status == 202 {
            t.deferred = true;
            // The jobs Worker says what the job holds, which differs from the first
            // reservation when a free call did not cover it.
            let held_mc = header_of(&reply.headers, "X-Fnchain-Credits-Mc")
                .and_then(|v| v.parse::<i64>().ok());
            if let (Some(mc), Some(r)) = (held_mc, t.reservation.as_mut()) {
                r.credits = mc;
            }
        }
        Ok(Success {
            status: reply.status,
            body: reply.body,
            api_version,
        })
    } else {
        Err(Failure::remote(reply.status, reply.body))
    }
}
