//! The Worker side of the engine (ADR-027). A domain Worker is one line:
//!
//! ```ignore
//! #[event(fetch)]
//! async fn fetch(req: Request, env: Env, _: Context) -> worker::Result<Response> {
//!     snapfzz_shared_edge::serve::serve(&snapfzz_evm_core::engine(), req, env).await
//! }
//! ```
//!
//! The gateway has already checked the key, resolved the version and taken the
//! lease; it calls `POST /internal/call` with `X-Snapfzz-Api-Id` and
//! `X-Snapfzz-Api-Version` (the major). The Worker answers with the output and
//! `X-Api-Version: <id>@<semver>`.

use crate::{internal, log, now_ms, read_json, request_id};
use futures::future::LocalBoxFuture;
use serde_json::{Value, json};
use snapfzz_shared_core::catalog::parse_major;
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_engine::{Ctx, Engine, Rpc};
use std::rc::Rc;
use worker::{Env, Method, Request, Response};

pub const API_ID: &str = "X-Snapfzz-Api-Id";
pub const API_MAJOR: &str = "X-Snapfzz-Api-Version";

/// Node access from a Worker: `RPC_<NETWORK>` holds the node URL, with the
/// network upper-cased and `:` as `_` (`evm:1` → `RPC_EVM_1`).
pub struct EdgeRpc {
    env: Env,
}

impl EdgeRpc {
    pub fn new(env: Env) -> Self {
        EdgeRpc { env }
    }
}

pub fn rpc_var(network: &str) -> String {
    format!(
        "RPC_{}",
        network.to_ascii_uppercase().replace([':', '-', '.'], "_")
    )
}

impl Rpc for EdgeRpc {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let url = crate::secret(&self.env, &rpc_var(&network));
        Box::pin(async move {
            let url =
                url.map_err(|_| ApiError::upstream(format!("no node configured for {network}")))?;
            let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
                .to_string();
            let headers = [("content-type", "application/json".to_string())];
            let (status, text) = crate::https(Method::Post, &url, &headers, Some(body)).await?;
            if !(200..300).contains(&status) {
                return Err(ApiError::upstream(format!(
                    "{network} node answered {status}"
                )));
            }
            let v: Value = serde_json::from_str(&text)
                .map_err(|_| ApiError::upstream("node sent invalid JSON"))?;
            match v.get("error") {
                Some(e) => Err(ApiError::upstream(format!("{network} {method}: {e}"))),
                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
            }
        })
    }
}

fn header(req: &Request, name: &str) -> Option<String> {
    req.headers().get(name).ok().flatten()
}

async fn route(
    engine: &Engine,
    req: &mut Request,
    env: &Env,
    rid: &str,
) -> Result<Response, ApiError> {
    let path = req.path();
    match (req.method(), path.as_str()) {
        (Method::Get, "/health") => {
            let apis: Vec<String> = engine.apis().map(|a| a.tag()).collect();
            let body = json!({ "ok": true, "domain": engine.domain, "version": snapfzz_shared_core::VERSION, "apis": apis });
            crate::json(200, &body, rid).map_err(internal("response"))
        }
        (Method::Post, "/internal/call") => {
            crate::require_internal(req, env)?;
            let id = header(req, API_ID).ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))?;
            let major = header(req, API_MAJOR)
                .as_deref()
                .and_then(parse_major)
                .ok_or_else(|| ApiError::of(&codes::INVALID_VERSION))?;
            let input: Value = read_json(req).await?;
            let ctx = Ctx::new(rid, Rc::new(EdgeRpc::new(env.clone())));
            let (out, api) = engine.dispatch(&id, major, input, ctx).await?;
            let res = crate::json(200, &out, rid).map_err(internal("response"))?;
            res.headers()
                .set("X-Api-Version", &api.tag())
                .map_err(internal("header"))?;
            Ok(res)
        }
        _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
    }
}

/// Serve an engine: health, and signed internal calls from the gateway.
pub async fn serve(engine: &Engine, mut req: Request, env: Env) -> worker::Result<Response> {
    let rid = request_id(&req);
    let started = now_ms();
    let api = header(&req, API_ID);
    let result = route(engine, &mut req, &env, &rid).await;
    let (status, code) = match &result {
        Ok(r) => (r.status_code(), None),
        Err(e) => (e.status(), Some(e.code())),
    };
    log(
        engine.domain,
        "call",
        json!({ "api": api, "status": status, "code": code, "request_id": rid, "latency_ms": now_ms() - started }),
    );
    crate::respond(result, &rid)
}
