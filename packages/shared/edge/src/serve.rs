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
use snapfzz_shared_engine::{Ctx, Engine, Rpc};
use std::rc::Rc;
use worker::{Env, Method, Request, Response};

pub const API_ID: &str = "X-Snapfzz-Api-Id";
pub const API_MAJOR: &str = "X-Snapfzz-Api-Version";
/// Set to `1` by the gateway when the account has the `white_label` perk.
pub const WHITE_LABEL: &str = "X-Snapfzz-White-Label";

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

pub use snapfzz_shared_core::networks::rpc_var;

impl Rpc for EdgeRpc {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        // Only a listed network becomes the name of a secret (L8).
        let url = match rpc_var(&network) {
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

fn header(req: &Request, name: &str) -> Option<String> {
    req.headers().get(name).ok().flatten()
}

/// Adds what a Worker has beyond RPC to the context, such as a browser.
pub type Extend = fn(Ctx, &Env) -> Ctx;

async fn route(
    engine: &Engine,
    req: &mut Request,
    env: &Env,
    rid: &str,
    extend: Extend,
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
            let white_label = header(req, WHITE_LABEL).as_deref() == Some("1");
            let ctx = extend(
                Ctx::new(rid, Rc::new(EdgeRpc::new(env.clone()))).with_white_label(white_label),
                env,
            );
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
pub async fn serve(engine: &Engine, req: Request, env: Env) -> worker::Result<Response> {
    serve_with(engine, req, env, |ctx, _| ctx).await
}

/// [`serve`] with `extend` run on every call's context, for Workers that hold a
/// browser or another port besides node RPC.
pub async fn serve_with(
    engine: &Engine,
    mut req: Request,
    env: Env,
    extend: Extend,
) -> worker::Result<Response> {
    let rid = request_id(&req);
    let started = now_ms();
    let api = header(&req, API_ID);
    let result = match crate::check_environment(&env) {
        Ok(()) => route(engine, &mut req, &env, &rid, extend).await,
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
