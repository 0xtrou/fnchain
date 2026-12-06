//! `snapfzz-status-probe` (ADR-030): checks every user-facing component once a
//! minute from a Durable Object alarm and serves the public status view.
//!
//! - `GET /v1/status`: the view from `snapfzz_status_core::view`, cached 30 s.
//!   Public, read-only, no credentials, so any origin may read it.
//! - `GET /health`.
//! - `POST /internal/run` (signed): run one probe now.

mod probe;
mod store;

pub use probe::StatusDO;

use serde_json::json;
use snapfzz_shared_core::{ApiError, VERSION, codes};
use snapfzz_shared_edge as edge;
use snapfzz_status_core::DOMAIN;
use worker::{Cache, Context, Env, Method, Request, Response, Stub, event};

/// Browsers and the Cloudflare cache keep the view this long. The probe runs
/// once a minute, so a reader is at most about 90 s behind.
const MAX_AGE_S: u32 = 30;

fn cors(res: &mut Response) -> worker::Result<()> {
    let h = res.headers_mut();
    h.set("Access-Control-Allow-Origin", "*")?;
    h.set("Access-Control-Allow-Methods", "GET, OPTIONS")?;
    h.set("Access-Control-Max-Age", "86400")?;
    Ok(())
}

fn prober(env: &Env) -> Result<Stub, ApiError> {
    let ns = env
        .durable_object("PROBE")
        .map_err(edge::internal("durable object PROBE"))?;
    ns.id_from_name("main")
        .and_then(|id| id.get_stub())
        .map_err(edge::internal("durable object PROBE"))
}

/// Make sure the alarm is set. Cheap, and it restarts the schedule after a
/// first deploy without a separate step.
async fn arm(env: Env) {
    let armed = match prober(&env) {
        Ok(stub) => stub
            .fetch_with_str("https://status.internal/arm")
            .await
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Err(e) => Err(e.message),
    };
    if let Err(message) = armed {
        edge::log(DOMAIN, "arm_failed", json!({ "message": message }));
    }
}

async fn status(req: &Request, env: &Env, ctx: &Context, rid: &str) -> Result<Response, ApiError> {
    let cache = Cache::default();
    let key = snapfzz_status_core::cache_key(req.url().map_err(edge::internal("url"))?.as_str());
    if let Ok(Some(hit)) = cache.get(key.as_str(), false).await {
        return Ok(hit);
    }
    let view = store::view(&store::db(env)?, edge::now_ms()).await?;
    let mut res = edge::json(200, &view, rid).map_err(edge::internal("response"))?;
    res.headers_mut()
        .set("Cache-Control", &format!("public, max-age={MAX_AGE_S}"))
        .map_err(edge::internal("header"))?;
    cors(&mut res).map_err(edge::internal("header"))?;
    if let Ok(copy) = res.cloned() {
        let _ = cache.put(key.as_str(), copy).await;
    }
    ctx.wait_until(arm(env.clone()));
    Ok(res)
}

async fn route(
    req: &mut Request,
    env: &Env,
    ctx: &Context,
    rid: &str,
) -> Result<Response, ApiError> {
    edge::check_environment(env)?;
    let out = |status: u16, v: serde_json::Value| {
        edge::json(status, &v, rid).map_err(edge::internal("response"))
    };
    match (req.method(), req.path().as_str()) {
        (Method::Options, _) => {
            let mut res = Response::empty()
                .map_err(edge::internal("response"))?
                .with_status(204);
            cors(&mut res).map_err(edge::internal("header"))?;
            Ok(res)
        }
        (Method::Get, "/v1/status") => status(req, env, ctx, rid).await,
        (Method::Get, "/health") => out(
            200,
            json!({ "ok": true, "domain": DOMAIN, "version": VERSION }),
        ),
        (Method::Post, "/internal/run") => {
            edge::read_internal(req, env, edge::MAX_SMALL_BODY).await?;
            let mut res = prober(env)?
                .fetch_with_str("https://status.internal/run")
                .await
                .map_err(|e| ApiError::internal(format!("probe run: {e}")))?;
            let ok = res.status_code() == 200;
            let _ = res.text().await;
            if !ok {
                return Err(ApiError::internal(
                    "probe run failed; see the probe_failed log line",
                ));
            }
            out(200, json!({ "ok": true }))
        }
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    // First: the edge guard (ADR-033). It fails open, so the status page never
    // depends on the security Worker or the snapshot.
    if let Some(mut res) =
        snapfzz_security_edge::guard(&req, &env, &ctx, snapfzz_security_edge::Surface::Status).await
    {
        cors(&mut res)?;
        return Ok(res);
    }
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let result = route(&mut req, &env, &ctx, &rid).await;
    let (status, code) = match &result {
        Ok(r) => (r.status_code(), None),
        Err(e) => (e.status(), Some(e.code())),
    };
    edge::log(
        DOMAIN,
        "request",
        json!({ "method": req.method().to_string(), "path": req.path(), "status": status, "code": code,
                "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    edge::respond(result, DOMAIN, &rid)
}
