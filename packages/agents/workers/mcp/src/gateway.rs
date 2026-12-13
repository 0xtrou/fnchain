//! `invoke_resource_action` as a normal API call through the `GATEWAY` service
//! binding, with the caller's own credential (ADR-022 §5). Billing, versions,
//! limits and feedback URLs are the gateway's, identical to HTTP.

use fnchain_agents_core::{GatewayReply, InvokePlan};
use fnchain_shared_core::{ApiError, internal};
use fnchain_shared_edge::{self as edge};
use serde_json::{Value, json};
use worker::{Env, Headers, Method, Request, RequestInit};

/// The channel header. The gateway honours it only with a valid `X-Fnchain-Internal`
/// signature, so a client cannot label its own calls as MCP.
pub const CHANNEL: &str = "X-Fnchain-Channel";

fn header(h: &Headers, name: &str) -> Option<String> {
    h.get(name).ok().flatten()
}

pub async fn invoke(
    env: &Env,
    plan: &InvokePlan,
    token: &str,
    request_id: &str,
) -> Result<GatewayReply, ApiError> {
    let secret = edge::secret(env, "INTERNAL_SECRET")?;
    let fetcher = env
        .service("GATEWAY")
        .map_err(edge::internal("service binding GATEWAY"))?;
    let method = if plan.method == "GET" {
        Method::Get
    } else {
        Method::Post
    };
    let headers = Headers::new();
    let set = |k: &str, v: &str| headers.set(k, v).map_err(edge::internal("header"));
    // The signature covers the path, the query and the body, as the gateway verifies it.
    let (signed_path, query) = internal::split_query(&plan.path);
    let payload = plan.body.as_ref().map(Value::to_string).unwrap_or_default();
    set(
        internal::HEADER,
        &internal::sign(
            &secret,
            edge::now_ms(),
            method.as_ref(),
            signed_path,
            query,
            payload.as_bytes(),
        ),
    )?;
    set("Authorization", &format!("Bearer {token}"))?;
    set("Content-Type", "application/json")?;
    set("Accept", "application/json")?;
    set(CHANNEL, "mcp")?;
    set("X-Request-Id", request_id)?;
    if let Some(v) = &plan.version {
        set("Fnchain-Version", v)?;
    }
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(headers);
    if plan.body.is_some() {
        init.with_body(Some(payload.into()));
    }
    let url = format!("https://gateway.internal{}", plan.path);
    let req = Request::new_with_init(&url, &init).map_err(edge::internal("request"))?;
    let mut res = fetcher
        .fetch_request(req)
        .await
        .map_err(|e| ApiError::upstream(format!("gateway: {e}")))?;
    let text = res.text().await.unwrap_or_default();
    let body: Value = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }))
    };
    let h = res.headers();
    Ok(GatewayReply {
        status: res.status_code(),
        body,
        request_id: header(h, "X-Request-Id"),
        api_version: header(h, "X-Api-Version"),
        credits_used: header(h, "X-Credits-Used"),
        credits_remaining: header(h, "X-Credits-Remaining"),
        feedback_url: header(h, "X-Feedback-Url"),
        deprecation: header(h, "Deprecation"),
        sunset: header(h, "Sunset"),
    })
}
