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

use crate::{internal, log, now_ms, request_id};
use futures::future::LocalBoxFuture;
use serde_json::{Value, json};
use snapfzz_shared_core::catalog::parse_major;
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_engine::{Ctx, Engine, Rpc, Tools};
use std::rc::Rc;
use worker::{Env, Method, Request, Response};

/// The Worker var that holds the origin of the VPS containers.
pub const TOOLS_ORIGIN_VAR: &str = "EVM_CONTAINERS_ORIGIN";
pub const API_ID: &str = "X-Snapfzz-Api-Id";
pub const API_MAJOR: &str = "X-Snapfzz-Api-Version";

/// Node access from a Worker: `RPC_<NETWORK>` holds the node URL, with the
/// network upper-cased and `:` as `_` (`evm:1` → `RPC_EVM_1`). `bundler:evm:1`
/// reads `BUNDLER_EVM_1` the same way.
pub struct EdgeRpc {
    env: Env,
}

impl EdgeRpc {
    pub fn new(env: Env) -> Self {
        EdgeRpc { env }
    }
}

pub use snapfzz_shared_core::networks::{port_var, rpc_var};

impl Rpc for EdgeRpc {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        // Only a listed network becomes the name of a secret (L8): its node
        // (`RPC_*`) or, with the `bundler:` prefix, its ERC-4337 bundler (`BUNDLER_*`).
        let url = match port_var(&network) {
            Some(var) => crate::secret(&self.env, &var),
            None => Err(ApiError::invalid(
                "network",
                "This network is not supported.",
            )),
        };
        Box::pin(async move {
            let url = match url {
                Ok(u) => u,
                Err(e) if e.code() == codes::INVALID_INPUT.code => return Err(e),
                Err(_) => {
                    return Err(ApiError::upstream(format!(
                        "no node configured for {network}"
                    )));
                }
            };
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

/// Tools that run on the VPS containers (`toolchain.compile` is `POST /compile`).
/// `EVM_CONTAINERS_ORIGIN`-style var named by `origin_var` holds the HTTPS origin;
/// each call carries the internal signature, which the container verifies.
pub struct EdgeTools {
    env: Env,
    origin_var: &'static str,
}

impl EdgeTools {
    pub fn new(env: Env, origin_var: &'static str) -> Self {
        EdgeTools { env, origin_var }
    }
}

/// `toolchain.compile` becomes `/compile`: the part after the first dot.
fn tool_path(tool: &str) -> Option<String> {
    let (name, op) = tool.split_once('.')?;
    let ok = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    (ok(name) && ok(op)).then(|| format!("/{op}"))
}

impl Tools for EdgeTools {
    fn call(&self, tool: String, input: Value) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let origin = crate::var(&self.env, self.origin_var);
        let secret = crate::secret(&self.env, "INTERNAL_SECRET");
        let name = self.origin_var;
        Box::pin(async move {
            let path = tool_path(&tool)
                .ok_or_else(|| ApiError::internal(format!("bad tool name {tool}")))?;
            let origin = origin
                .filter(|o| o.starts_with("https://"))
                .ok_or_else(|| {
                    ApiError::upstream(format!("{name} is not set to an https origin"))
                })?;
            let secret = secret?;
            let body = input.to_string();
            let sig = internal::sign(&secret, now_ms(), "POST", &path, "", body.as_bytes());
            let headers = [
                (internal::HEADER, sig),
                ("content-type", "application/json".to_string()),
            ];
            let url = format!("{}{path}", origin.trim_end_matches('/'));
            let (status, text) = crate::https(Method::Post, &url, &headers, Some(body)).await?;
            let v: Value = serde_json::from_str(&text)
                .map_err(|_| ApiError::upstream(format!("{tool} sent invalid JSON ({status})")))?;
            if (200..300).contains(&status) {
                Ok(v)
            } else {
                Err(ApiError::upstream(format!(
                    "{tool} answered {status}: {}",
                    v["message"].as_str().unwrap_or("")
                )))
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
            // The signature covers the body, so it is checked once the body is read.
            let input: Value = crate::read_internal_json(req, env, crate::MAX_BODY).await?;
            let id = header(req, API_ID).ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))?;
            let major = header(req, API_MAJOR)
                .as_deref()
                .and_then(parse_major)
                .ok_or_else(|| ApiError::of(&codes::INVALID_VERSION))?;
            let ctx = Ctx::new(rid, Rc::new(EdgeRpc::new(env.clone())))
                .with_tools(Rc::new(EdgeTools::new(env.clone(), TOOLS_ORIGIN_VAR)));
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
    let result = match crate::check_environment(&env) {
        Ok(()) => route(engine, &mut req, &env, &rid).await,
        Err(e) => Err(e),
    };
    let (status, code) = match &result {
        Ok(r) => (r.status_code(), None),
        Err(e) => (e.status(), Some(e.code())),
    };
    log(
        engine.domain,
        "call",
        json!({ "api": api, "status": status, "code": code, "request_id": rid, "latency_ms": now_ms() - started }),
    );
    crate::respond(result, engine.domain, &rid)
}

#[cfg(test)]
mod tests {
    use super::tool_path;

    #[test]
    fn tool_names_map_to_routes() {
        assert_eq!(tool_path("toolchain.compile").as_deref(), Some("/compile"));
        assert_eq!(tool_path("toolchain.../x"), None);
        assert_eq!(tool_path("compile"), None);
    }
}
