//! `snapfzz-billing-account`: the Worker that holds the `AccountDO` Durable
//! Object (ADR-028). It has no public route; the gateway and the billing Worker
//! reach the object through their `ACCOUNTS` bindings (`script_name`). Billing
//! deploys therefore never restart the object every API call depends on.

mod do_account;

pub use do_account::AccountDO;

use serde_json::json;
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_edge as edge;
use worker::{Context, Env, Request, Response, event};

pub const DOMAIN: &str = "billing";

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> worker::Result<Response> {
    let rid = edge::request_id(&req);
    let result = match edge::check_environment(&env) {
        Ok(()) if req.path() == "/health" => Response::from_json(&json!({ "ok": true }))
            .map_err(|e| ApiError::internal(e.to_string())),
        Ok(()) => Err(ApiError::of(&codes::NOT_FOUND)),
        Err(e) => Err(e),
    };
    edge::respond(result, DOMAIN, &rid)
}
