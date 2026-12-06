//! `snapfzz-agents-mcp`: the MCP server (ADR-022), Streamable HTTP with JSON-RPC 2.0.
//!
//! `POST /mcp` takes the methods `snapfzz_agents_core::rpc` dispatches (tools,
//! resources and the Skills extension, ADR-022 and ADR-034) and answers with
//! `application/json` (no session, no server push). Unauthenticated requests get
//! `401` with `WWW-Authenticate: Bearer resource_metadata=…` so OAuth clients
//! start the flow (RFC 9728). The discovery tools read the generated catalog; only
//! `invoke_resource_action` leaves this Worker, through the gateway.

mod auth;
mod gateway;

use serde_json::{Value, json};
use snapfzz_agents_core::{McpData, Step, dispatch, rpc};
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_edge as edge;
use worker::{Context, Env, Method, Request, Response, event};

pub const DOMAIN: &str = "agents";

fn resource(env: &Env) -> String {
    edge::var(env, "MCP_RESOURCE").unwrap_or_else(|| "http://127.0.0.1:8792/mcp".into())
}

fn issuer(env: &Env) -> String {
    edge::var(env, "OAUTH_ISSUER").unwrap_or_else(|| "http://127.0.0.1:8788".into())
}

/// `https://mcp.example.com` for `https://mcp.example.com/mcp`.
fn origin(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => format!("{scheme}://{}", rest.split('/').next().unwrap_or(rest)),
        None => url.to_string(),
    }
}

fn metadata_url(env: &Env) -> String {
    format!(
        "{}/.well-known/oauth-protected-resource",
        origin(&resource(env))
    )
}

/// RFC 9728 document: this server and its one authorization server.
fn protected_resource(env: &Env) -> Value {
    json!({
        "resource": resource(env),
        "authorization_servers": [issuer(env)],
        "scopes_supported": ["apis", "usage", "pay_links"],
        "bearer_methods_supported": ["header"],
        "resource_name": "Snapfzz",
    })
}

fn cors(res: &mut Response) -> worker::Result<()> {
    let h = res.headers_mut();
    h.set("Access-Control-Allow-Origin", "*")?;
    h.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")?;
    h.set(
        "Access-Control-Allow-Headers",
        "Authorization, Content-Type, Accept, MCP-Protocol-Version, Mcp-Session-Id",
    )?;
    h.set(
        "Access-Control-Expose-Headers",
        "WWW-Authenticate, Mcp-Session-Id",
    )?;
    Ok(())
}

/// What the log line says about a request. Never payloads.
#[derive(Default)]
struct Trace {
    tool: Option<String>,
    account_id: Option<String>,
    key_id: Option<String>,
    mode: Option<&'static str>,
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    // First: the edge guard (ADR-033).
    if let Some(res) =
        snapfzz_security_edge::guard(&req, &env, &ctx, snapfzz_security_edge::Surface::Mcp).await
    {
        return Ok(res);
    }
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let path = req.path();
    let method = req.method();
    let mut trace = Trace::default();
    let result = match edge::check_environment(&env) {
        Ok(()) => route(&mut req, &env, &method, &path, &rid, &mut trace).await,
        Err(e) => Err(e),
    };
    let (status, code) = match &result {
        Ok(r) => (r.status_code(), None),
        Err(e) => (e.status(), Some(e.code())),
    };
    edge::log(
        DOMAIN,
        "request",
        json!({ "method": method.to_string(), "path": path, "tool": trace.tool, "account_id": trace.account_id,
            "key_id": trace.key_id, "mode": trace.mode, "status": status, "code": code,
            "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    let mut res = edge::respond(result, DOMAIN, &rid)?;
    if status == 401 {
        res.headers_mut().set(
            "WWW-Authenticate",
            &format!("Bearer resource_metadata=\"{}\"", metadata_url(&env)),
        )?;
    }
    cors(&mut res)?;
    Ok(res)
}

async fn route(
    req: &mut Request,
    env: &Env,
    method: &Method,
    path: &str,
    rid: &str,
    trace: &mut Trace,
) -> Result<Response, ApiError> {
    let json_out =
        |status: u16, v: &Value| edge::json(status, v, rid).map_err(edge::internal("response"));
    match (method, path.trim_end_matches('/')) {
        (Method::Options, _) => Ok(Response::empty()
            .map_err(edge::internal("response"))?
            .with_status(204)),
        (
            Method::Get,
            "/.well-known/oauth-protected-resource" | "/.well-known/oauth-protected-resource/mcp",
        ) => json_out(200, &protected_resource(env)),
        (Method::Post, "/mcp") => mcp_post(req, env, rid, trace).await,
        (Method::Get | Method::Delete, "/mcp") => {
            // Stateless server: nothing to stream and no session to end.
            let mut res = Response::empty()
                .map_err(edge::internal("response"))?
                .with_status(405);
            res.headers_mut()
                .set("Allow", "POST, OPTIONS")
                .map_err(edge::internal("header"))?;
            Ok(res)
        }
        (Method::Get, "/health") => json_out(
            200,
            &json!({ "ok": true, "version": snapfzz_shared_core::VERSION,
                "resources": McpData::get().resources.len() }),
        ),
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}

/// One message, answered. Returns `None` for notifications.
async fn handle_message(
    env: &Env,
    caller: &auth::Caller,
    msg: &Value,
    trace: &mut Trace,
) -> Option<Value> {
    if trace.tool.is_none() {
        trace.tool = msg
            .pointer("/params/name")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    match dispatch(McpData::get(), msg) {
        Step::Done(r) => r,
        Step::Invoke { id, plan } => Some(
            match gateway::invoke(env, &plan, &caller.token, &edge::new_request_id()).await {
                Ok(reply) => rpc::finish(id, &plan, &reply),
                Err(e) => rpc::finish_error(id, &e),
            },
        ),
    }
}

async fn mcp_post(
    req: &mut Request,
    env: &Env,
    rid: &str,
    trace: &mut Trace,
) -> Result<Response, ApiError> {
    let caller = auth::authenticate(req, env).await?;
    trace.account_id = Some(caller.info.account_id.clone());
    trace.key_id = Some(caller.info.key_id.clone());
    trace.mode = Some(caller.info.mode.as_str());
    let bytes = edge::read_body(req, edge::MAX_BODY).await?;
    let out =
        |status: u16, v: &Value| edge::json(status, v, rid).map_err(edge::internal("response"));
    let msg: Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(_) => {
            return out(
                400,
                &rpc::error(Value::Null, rpc::PARSE_ERROR, "Body is not valid JSON."),
            );
        }
    };
    let reply = match &msg {
        Value::Array(batch) if !batch.is_empty() => {
            let mut replies = Vec::new();
            for m in batch {
                if let Some(r) = handle_message(env, &caller, m, trace).await {
                    replies.push(r);
                }
            }
            (!replies.is_empty()).then_some(Value::Array(replies))
        }
        Value::Array(_) => Some(rpc::error(
            Value::Null,
            rpc::INVALID_REQUEST,
            "Empty batch.",
        )),
        m => handle_message(env, &caller, m, trace).await,
    };
    match reply {
        Some(v) => out(200, &v),
        None => Ok(Response::empty()
            .map_err(edge::internal("response"))?
            .with_status(202)),
    }
}
