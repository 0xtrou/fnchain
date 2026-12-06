//! `/v1/jobs`, `/v1/jobs/{id}`, `/v1/jobs/{id}/result`, `/v1/jobs/{id}/cancel` and
//! `/v1/uploads` (FR-JOB-2, FR-JOB-3). The gateway checks the key and hands the
//! account to the jobs Worker in a signed call. These are not API calls: they
//! cost no credits, and an accepted job's raw event comes from the jobs Worker.

use crate::call::well_formed;
use crate::{add_cors, keys};
use serde_json::{Value, json};
use snapfzz_gateway_core::DOMAIN;
use snapfzz_shared_core::{ApiError, codes, internal};
use snapfzz_shared_edge as edge;
use worker::{Env, Headers, Method, Request, RequestInit, Response};

const BINDING: &str = "JOBS";

pub async fn handle(mut req: Request, env: &Env, rid: &str) -> worker::Result<Response> {
    let mut res = match run(&mut req, env, rid).await {
        Ok(r) => r,
        Err(e) => edge::error(&e, DOMAIN, rid)?,
    };
    add_cors(&mut res)?;
    res.headers_mut().set("Cache-Control", "no-store")?;
    Ok(res)
}

fn query_of(req: &Request, name: &str) -> Option<String> {
    req.url()
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

/// One signed request to the jobs Worker. `body` is signed with the request; a
/// streamed upload is not (`stream`), and its signature covers the path and query.
async fn send(
    env: &Env,
    method: Method,
    path: &str,
    query: &str,
    body: Option<Vec<u8>>,
    stream: Option<(worker::wasm_bindgen::JsValue, String)>,
) -> Result<Response, ApiError> {
    let secret = edge::secret(env, "INTERNAL_SECRET")?;
    let fetcher = env
        .service(BINDING)
        .map_err(edge::internal("service binding JOBS"))?;
    let headers = Headers::new();
    let signed_body = body.as_deref().unwrap_or_default();
    headers
        .set(
            internal::HEADER,
            &internal::sign(
                &secret,
                edge::now_ms(),
                method.as_ref(),
                path,
                query,
                signed_body,
            ),
        )
        .map_err(edge::internal("header"))?;
    headers
        .set("Content-Type", "application/json")
        .map_err(edge::internal("header"))?;
    let mut init = RequestInit::new();
    init.with_method(method);
    if let Some(b) = body {
        init.with_body(Some(b.into()));
    }
    if let Some((s, len)) = stream {
        headers
            .set("Content-Length", &len)
            .map_err(edge::internal("header"))?;
        headers
            .set("Content-Type", "application/octet-stream")
            .map_err(edge::internal("header"))?;
        init.with_body(Some(s));
    }
    init.with_headers(headers);
    let url = if query.is_empty() {
        format!("https://jobs.internal{path}")
    } else {
        format!("https://jobs.internal{path}?{query}")
    };
    let req = Request::new_with_init(&url, &init).map_err(edge::internal("request"))?;
    fetcher
        .fetch_request(req)
        .await
        .map_err(|e| ApiError::upstream(format!("jobs: {e}")))
}

/// The jobs Worker's answer as ours: errors are checked for the FR-GW-5 shape (jobs
/// codes are not in the platform registry, so they cannot go through `remote_error`).
async fn pass(mut up: Response, rid: &str) -> Result<Response, ApiError> {
    let status = up.status_code();
    if (200..300).contains(&status) {
        let body: Value = up
            .json()
            .await
            .map_err(|_| ApiError::upstream("jobs sent a body that is not JSON"))?;
        return edge::json(status, &body, rid).map_err(edge::internal("response"));
    }
    let body: Value = up.json().await.unwrap_or(Value::Null);
    match well_formed(status, &body) {
        Some(mut b) => {
            if let Some(e) = b.get_mut("error").and_then(Value::as_object_mut) {
                e.insert("request_id".into(), rid.into());
            }
            edge::json(status, &b, rid).map_err(edge::internal("response"))
        }
        None => Err(ApiError::upstream(format!(
            "jobs answered {status} without a well-formed error body"
        ))),
    }
}

async fn run(req: &mut Request, env: &Env, rid: &str) -> Result<Response, ApiError> {
    edge::check_environment(env)?;
    let who = keys::authenticate(req, env).await?;
    who.require_scope("apis")?;
    let path = req.path();
    let method = req.method();
    let parts: Vec<&str> = path.trim_start_matches("/v1/").split('/').collect();
    let account = json!({ "account_id": who.account_id, "mode": who.mode.as_str() });
    let call = |what: &str, mut extra: Value| {
        if let (Some(o), Some(a)) = (extra.as_object_mut(), account.as_object()) {
            o.extend(a.clone());
        }
        (
            format!("/internal/jobs/{what}"),
            extra.to_string().into_bytes(),
        )
    };
    match (method, parts.as_slice()) {
        (Method::Post, ["uploads"]) => {
            let len = req
                .headers()
                .get("Content-Length")
                .ok()
                .flatten()
                .ok_or_else(|| {
                    ApiError::new(
                        &codes::INVALID_INPUT,
                        "An upload needs a Content-Length header.",
                    )
                })?;
            let body = req
                .inner()
                .body()
                .ok_or_else(|| ApiError::new(&codes::INVALID_INPUT, "The upload has no body."))?;
            let query = format!("account={}&mode={}", who.account_id, who.mode.as_str());
            let up = send(
                env,
                Method::Put,
                "/internal/uploads",
                &query,
                None,
                Some((body.into(), len)),
            )
            .await?;
            pass(up, rid).await
        }
        (Method::Get, ["jobs"]) => {
            let extra = json!({
                "before": query_of(req, "before").and_then(|v| v.parse::<i64>().ok()),
                "limit": query_of(req, "limit").and_then(|v| v.parse::<i64>().ok()),
            });
            let (p, b) = call("list", extra);
            pass(send(env, Method::Post, &p, "", Some(b), None).await?, rid).await
        }
        (Method::Get, ["jobs", id]) => {
            let (p, b) = call("get", json!({ "job_id": id }));
            pass(send(env, Method::Post, &p, "", Some(b), None).await?, rid).await
        }
        (Method::Post, ["jobs", id, "cancel"]) => {
            let (p, b) = call("cancel", json!({ "job_id": id }));
            pass(send(env, Method::Post, &p, "", Some(b), None).await?, rid).await
        }
        (Method::Get, ["jobs", id, "result"]) => {
            let (p, b) = call("result", json!({ "job_id": id }));
            let mut up = send(env, Method::Post, &p, "", Some(b), None).await?;
            if up.status_code() != 200 {
                return pass(up, rid).await;
            }
            // The file is streamed through, never held in memory.
            let content_type = up.headers().get("Content-Type").ok().flatten();
            let disposition = up.headers().get("Content-Disposition").ok().flatten();
            let stream = up.stream().map_err(edge::internal("result stream"))?;
            let mut res = Response::from_stream(stream).map_err(edge::internal("response"))?;
            let h = res.headers_mut();
            h.set(
                "Content-Type",
                content_type
                    .as_deref()
                    .unwrap_or("application/octet-stream"),
            )
            .map_err(edge::internal("header"))?;
            if let Some(d) = disposition {
                h.set("Content-Disposition", &d)
                    .map_err(edge::internal("header"))?;
            }
            h.set("X-Request-Id", rid)
                .map_err(edge::internal("header"))?;
            Ok(res)
        }
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}
