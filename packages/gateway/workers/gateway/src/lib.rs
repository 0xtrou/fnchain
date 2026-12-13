//! `fnchain-gateway-gateway`: the public API (`/v1/...`). One request goes through
//! `call::run`, is settled here (commit on 2xx, release otherwise, one raw
//! event) and answered with the platform headers (internal-contracts §3 to §6).

mod account;
mod call;
mod jobs;
mod keys;
mod search;

use call::{Failure, Success, Trace};
use fnchain_gateway_core::account::{credits_after, settle};
use fnchain_gateway_core::event::{Finished, Wire, channel, exchange, raw_event};
use fnchain_gateway_core::{CommitRequest, DOMAIN, ResponseMeta, Settle, cors, meta};
use fnchain_security_edge as security;
use fnchain_shared_core::event::Channel;
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::{ApiError, VERSION, codes};
use fnchain_shared_edge as edge;
use serde_json::{Value, json};
use worker::{Context, Env, Method, Request, Response, event};

fn add_cors(res: &mut Response) -> worker::Result<()> {
    for (k, v) in cors::headers() {
        res.headers_mut().set(k, v)?;
    }
    Ok(())
}

/// JSON response with CORS and the platform headers.
fn reply(
    status: u16,
    body: &Value,
    meta: &ResponseMeta,
    retry_after: Option<i64>,
) -> worker::Result<Response> {
    let mut res = edge::json(status, body, &meta.request_id)?;
    for (k, v) in meta.headers() {
        res.headers_mut().set(k, &v)?;
    }
    if let Some(s) = retry_after {
        res.headers_mut().set("Retry-After", &s.to_string())?;
    }
    add_cors(&mut res)?;
    Ok(res)
}

/// `/v1/feedback/*` and the team's `/v1/admin/feedback/*` (ADR-032) go to the feedback Worker,
/// and the owner's `/v1/admin/security/*` (ADR-033) to the security Worker, as they came in
/// (ADR-026). They have no key, no credits and no feedback URL of their own. Feedback submits
/// need no account, so the guard's feedback burst rule bounds what one address can write.
async fn forward(req: Request, env: &Env, rid: &str, binding: &str) -> worker::Result<Response> {
    let sent = match env.service(binding) {
        Ok(f) => f.fetch_request(req).await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let mut upstream = match sent {
        Ok(r) => r,
        Err(e) => {
            let err = ApiError::upstream(format!("{}: {e}", binding.to_lowercase()));
            let mut res = edge::error(&err, DOMAIN, rid)?;
            add_cors(&mut res)?;
            return Ok(res);
        }
    };
    let status = upstream.status_code();
    let content_type = upstream.headers().get("Content-Type").ok().flatten();
    let bytes = upstream.bytes().await?;
    let mut res = Response::from_bytes(bytes)?.with_status(status);
    let h = res.headers_mut();
    h.set(
        "Content-Type",
        content_type.as_deref().unwrap_or("application/json"),
    )?;
    h.set("X-Request-Id", rid)?;
    h.set("Cache-Control", "no-store")?;
    add_cors(&mut res)?;
    Ok(res)
}

fn origin(req: &Request, env: &Env) -> String {
    edge::var(env, "API_ORIGIN")
        .or_else(|| req.url().ok().map(|u| u.origin().ascii_serialization()))
        .unwrap_or_default()
}

/// Everything `settle_and_report` needs, owned so it can outlive the response.
struct Report {
    trace: Trace,
    rid: String,
    started: i64,
    status: u16,
    error_code: Option<String>,
    channel: Channel,
    colo: String,
    /// What went over the wire, for the audit record (ADR-031).
    wire: WireCopy,
}

/// The exchange as the gateway saw it, owned, before it is redacted.
struct WireCopy {
    method: String,
    path: String,
    query: Option<String>,
    request_headers: Vec<(String, String)>,
    response_headers: Vec<(String, String)>,
    response_body: Value,
}

/// After the response: commit or release the reservation, then send the one
/// raw event (ADR-015). Failures here never reach the client. A reservation
/// that is never settled is released by the AccountDO alarm, so a lost message
/// under-charges rather than over-charges (FR-CR-2).
async fn settle_and_report(env: Env, r: Report) {
    let Some(who) = r.trace.account.clone() else {
        return;
    };
    // An accepted job is settled by the jobs Worker when it ends.
    if r.trace.deferred {
        return;
    }
    let now = edge::now_ms();
    if let Some(held) = &r.trace.reservation {
        let result = match settle(r.trace.upstream_status) {
            Settle::Commit => {
                account::commit(
                    &env,
                    &who,
                    &CommitRequest {
                        reservation_id: held.reservation_id.clone(),
                        status: r.trace.upstream_status.unwrap_or(r.status),
                        latency_ms: now - r.started,
                    },
                )
                .await
            }
            Settle::Release => account::release(&env, &who, &held.reservation_id).await,
        };
        if let Err(e) = result {
            edge::log(
                DOMAIN,
                "settle_failed",
                json!({ "request_id": r.rid, "code": e.code(), "message": e.message }),
            );
        }
    }
    let audit = exchange(&Wire {
        method: &r.wire.method,
        path: &r.wire.path,
        query: r.wire.query.as_deref(),
        request_headers: r.wire.request_headers.clone(),
        request_body: &r.trace.request_body,
        response_headers: r.wire.response_headers.clone(),
        response_body: &r.wire.response_body,
    });
    let ev = raw_event(&Finished {
        request_id: &r.rid,
        started_ms: r.started,
        now_ms: now,
        account_id: &who.account_id,
        key_id: &who.key_id,
        mode: who.mode,
        api_id: &r.trace.api_id,
        api_version: r.trace.api_version,
        tier: &r.trace.tier,
        status: r.status,
        error_code: r.error_code.as_deref(),
        credits_list: r.trace.list_credits,
        pricing_version: &Pricing::get().version,
        reservation_id: r
            .trace
            .reservation
            .as_ref()
            .map(|h| h.reservation_id.as_str()),
        channel: r.channel,
        colo: &r.colo,
        exchange: Some(audit),
    });
    let sent = match env.queue("EVENTS") {
        Ok(q) => q.send(&ev).await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    if let Err(e) = sent {
        edge::log(
            DOMAIN,
            "event_lost",
            json!({ "request_id": r.rid, "message": e }),
        );
    }
}

async fn api_call(
    mut req: Request,
    env: Env,
    ctx: &Context,
    rid: String,
    started: i64,
) -> worker::Result<Response> {
    if let Err(e) = edge::check_environment(&env) {
        let mut res = edge::error(&e, DOMAIN, &rid)?;
        add_cors(&mut res)?;
        return Ok(res);
    }
    let feedback_secret = match edge::secret(&env, "FEEDBACK_SECRET") {
        Ok(s) => s,
        Err(e) => {
            let mut res = edge::error(&e, DOMAIN, &rid)?;
            add_cors(&mut res)?;
            return Ok(res);
        }
    };
    let origin = origin(&req, &env);
    let method = req.method().to_string();
    let path = req.path();
    let colo = req.cf().map(|c| c.colo()).unwrap_or_default();
    let query = req.url().ok().and_then(|u| u.query().map(str::to_string));

    let mut trace = Trace::default();
    let outcome = call::run(&mut req, &env, &rid, &mut trace).await;
    // The signature covers the body, so it can only be checked once it was read.
    let channel = channel(
        req.headers()
            .get("X-Fnchain-Channel")
            .ok()
            .flatten()
            .as_deref(),
        trace.internal_signed,
    );
    let (status, mut body, api_version) = match outcome {
        Ok(Success {
            status,
            body,
            api_version,
        }) => (status, body, api_version),
        Err(Failure {
            status,
            body,
            detail,
        }) => {
            if let Some(detail) = detail {
                edge::log(
                    DOMAIN,
                    "error_detail",
                    json!({ "request_id": rid, "detail": detail }),
                );
            }
            (status, body, None)
        }
    };
    let error_code = body
        .pointer("/error/code")
        .and_then(Value::as_str)
        .map(str::to_string);

    let account_id = trace.account.as_ref().map_or("", |a| a.account_id.as_str());
    let feedback_url = meta::feedback_url(
        &feedback_secret,
        &origin,
        &meta::Subject {
            request_id: &rid,
            account_id,
            api_id: &trace.api_id,
            api_version: trace.api_version,
            status,
        },
        edge::now_ms(),
    );
    let (credits_used, credits_remaining) = match &trace.reservation {
        Some(h) => {
            let (used, remaining) = credits_after(h, settle(trace.upstream_status));
            // The balance is only for connections granted `usage`.
            let may_see = trace.account.as_ref().is_none_or(|a| a.allows("usage"));
            (used, may_see.then_some(remaining))
        }
        None => (0, None),
    };
    let response_meta = ResponseMeta {
        request_id: rid.clone(),
        api_version: api_version.or_else(|| {
            (status < 300 && trace.api_version > 0)
                .then(|| format!("{}@{}", trace.api_id, trace.api_version))
        }),
        credits_used,
        credits_remaining,
        feedback_url: feedback_url.clone(),
        deprecation: trace.deprecation.clone(),
    };
    if status >= 400 {
        meta::decorate_error(&mut body, &rid, &feedback_url);
    }
    let retry_after = meta::retry_after(&body);

    edge::log(
        DOMAIN,
        "request",
        json!({ "method": method, "path": path, "api": trace.api_id, "api_version": trace.api_version,
                "account_id": trace.account.as_ref().map(|a| a.account_id.as_str()),
                "status": status, "code": error_code, "credits_mc": credits_used,
                "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    let request_headers: Vec<(String, String)> = req.headers().entries().collect();
    let res = reply(status, &body, &response_meta, retry_after)?;
    // The headers as sent, so the record shows what the client received.
    let response_headers: Vec<(String, String)> = res.headers().entries().collect();
    let report = Report {
        trace,
        rid,
        started,
        status,
        error_code,
        channel,
        colo,
        wire: WireCopy {
            method,
            path,
            query,
            request_headers,
            response_headers,
            response_body: body,
        },
    };
    ctx.wait_until(settle_and_report(env, report));
    Ok(res)
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    let started = edge::now_ms();
    // Always a fresh id: it is also the raw event's id, so it must be unique.
    let rid = edge::new_request_id();
    // First: the edge guard (ADR-033).
    if let Some(mut res) = security::guard(&req, &env, &ctx, security::Surface::Api).await {
        add_cors(&mut res)?;
        return Ok(res);
    }
    let path = req.path();
    let method = req.method();
    match (&method, path.as_str()) {
        (Method::Options, _) => {
            let mut res = Response::empty()?.with_status(204);
            add_cors(&mut res)?;
            Ok(res)
        }
        (Method::Get, "/health") => {
            let body = json!({ "ok": true, "domain": DOMAIN, "version": VERSION });
            let mut res = edge::json(200, &body, &rid)?;
            add_cors(&mut res)?;
            Ok(res)
        }
        (Method::Get, "/v1/search") => {
            let mut res = match search::answer(&req) {
                Ok(body) => {
                    let mut r = edge::json(200, &body, &rid)?;
                    r.headers_mut().set("Cache-Control", "public, max-age=60")?;
                    r
                }
                Err(e) => edge::error(&e, DOMAIN, &rid)?,
            };
            add_cors(&mut res)?;
            Ok(res)
        }
        _ if path == "/v1/feedback"
            || path.starts_with("/v1/feedback/")
            || path.starts_with("/v1/admin/feedback/") =>
        {
            forward(req, &env, &rid, "FEEDBACK").await
        }
        _ if path.starts_with("/v1/admin/security/") => forward(req, &env, &rid, "SECURITY").await,
        _ if path == "/v1/uploads" || path == "/v1/jobs" || path.starts_with("/v1/jobs/") => {
            jobs::handle(req, &env, &rid).await
        }
        _ if path.starts_with("/v1/") => api_call(req, env, &ctx, rid, started).await,
        _ => {
            let mut res = edge::error(&ApiError::of(&codes::ROUTE_NOT_FOUND), DOMAIN, &rid)?;
            add_cors(&mut res)?;
            Ok(res)
        }
    }
}
