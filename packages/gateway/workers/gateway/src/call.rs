//! The request lifecycle up to the domain Worker's answer
//! (phase-0-technical-design §3): route, auth, version, price, reserve, forward.
//! Settling and the response are in `lib.rs`.

use crate::account::{self, Reserved};
use crate::keys;
use futures::future::{Either, select};
use serde_json::{Map, Value};
use snapfzz_gateway_core::{CallPlan, KeyInfo, ReserveReply, ReserveRequest, meta, plan};
use snapfzz_shared_core::catalog::Catalog;
use snapfzz_shared_core::error::RemoteError;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::{ApiError, codes, time};
use snapfzz_shared_edge::{self as edge, InternalCall};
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
}

/// A failed request: status and a FR-GW-5 body, from us or passed through.
pub struct Failure {
    pub status: u16,
    pub body: Value,
}

impl From<ApiError> for Failure {
    fn from(e: ApiError) -> Self {
        Failure {
            status: e.status(),
            body: e.to_json(None),
        }
    }
}

impl Failure {
    /// An error body from the AccountDO or a domain Worker, kept as sent so
    /// domain codes (`evm.invalid_hex`) and extras (`pay_url`) survive. A
    /// non-2xx answer without an error body is `upstream_unavailable`.
    fn remote(status: u16, body: Value) -> Failure {
        if status >= 400 && RemoteError::parse(status, body.clone()).is_some() {
            Failure { status, body }
        } else {
            ApiError::upstream(format!("upstream answered {status} without an error body")).into()
        }
    }
}

pub struct Success {
    pub body: Value,
    /// `id@semver` from the domain Worker.
    pub api_version: Option<String>,
}

fn header(req: &Request, name: &str) -> Option<String> {
    req.headers().get(name).ok().flatten()
}

/// The JSON input: the body for POST, the query string for GET.
async fn input(req: &mut Request, method: &str) -> Result<Value, ApiError> {
    if let Some(n) = header(req, "Content-Length").and_then(|l| l.parse::<usize>().ok())
        && n > edge::MAX_BODY
    {
        return Err(ApiError::of(&codes::BODY_TOO_LARGE));
    }
    if method.eq_ignore_ascii_case("GET") {
        let mut m = Map::new();
        if let Ok(u) = req.url() {
            for (k, v) in u.query_pairs() {
                m.insert(k.into_owned(), Value::String(v.into_owned()));
            }
        }
        return Ok(Value::Object(m));
    }
    edge::read_json(req).await
}

/// Forward to the domain Worker. A Worker that does not answer in time counts
/// as a failed call, like any other error.
async fn forward(
    env: &Env,
    plan: &CallPlan<'_>,
    rid: &str,
    input: Value,
) -> Result<edge::InternalReply, ApiError> {
    let call = edge::call(
        env,
        InternalCall {
            binding: &plan.binding,
            method: Method::Post,
            path: "/internal/call".into(),
            body: Some(input),
            headers: vec![
                ("X-Snapfzz-Api-Id", plan.api.id.clone()),
                ("X-Snapfzz-Api-Version", plan.version.major.to_string()),
                ("X-Request-Id", rid.to_string()),
            ],
        },
    );
    let limit_ms = edge::var(env, "UPSTREAM_TIMEOUT_MS")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(snapfzz_gateway_core::UPSTREAM_TIMEOUT_MS);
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

    let today = time::date(edge::now_ms());
    let wanted = header(req, "Snapfzz-Version");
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
    let body = input(req, matched.api.method()).await?;

    let held = account::reserve(
        env,
        &who,
        &ReserveRequest {
            request_id: rid.to_string(),
            api_id: plan.api.id.clone(),
            api_version: plan.version.major,
            key_id: who.key_id.clone(),
            list_credits: plan.list_credits,
        },
    )
    .await?;
    match held {
        Reserved::Held(r) => t.reservation = Some(r),
        Reserved::Refused { status, body } => return Err(Failure::remote(status, body)),
    }

    let reply = match forward(env, &plan, rid, body).await {
        Ok(r) => r,
        Err(e) => return Err(e.into()),
    };
    t.upstream_status = Some(reply.status);
    if reply.ok() {
        let api_version = reply.headers.get("X-Api-Version").ok().flatten();
        Ok(Success {
            body: reply.body,
            api_version,
        })
    } else {
        Err(Failure::remote(reply.status, reply.body))
    }
}
