//! JSON-RPC 2.0 over MCP's Streamable HTTP: `initialize`, `ping`,
//! `tools/list`, `tools/call`. The server is stateless: no session id, no
//! server-initiated messages.

use crate::data::McpData;
use crate::tools::{self, InvokePlan};
use serde_json::{Map, Value, json};

/// Newest first.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;

/// What to do with one incoming message.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Answer now (`None` for a notification: HTTP 202, no body).
    Done(Option<Value>),
    /// Call the gateway, then answer with [`finish`].
    Invoke { id: Value, plan: InvokePlan },
}

pub fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn result(id: Value, r: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": r })
}

const INSTRUCTIONS: &str = "Snapfzz API Platform: small functional crypto APIs (input to output) across EVM, Solana, TON, Sui and Bitcoin. Call list_resources first (pass `query` to search), then list_resource_actions, then get_resource_action_schema, then invoke_resource_action. Calls use credits; failed calls cost nothing. Nothing here signs: transaction APIs return unsigned transactions.";

fn initialize(params: &Map<String, Value>) -> Value {
    let wanted = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let version = PROTOCOL_VERSIONS
        .iter()
        .find(|v| **v == wanted)
        .unwrap_or(&PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "snapfzz", "title": "Snapfzz API Platform", "version": snapfzz_shared_core::VERSION },
        "instructions": INSTRUCTIONS,
    })
}

/// Handle one JSON-RPC message.
pub fn dispatch(data: &McpData, msg: &Value) -> Step {
    let Some(obj) = msg.as_object() else {
        return Step::Done(Some(error(
            Value::Null,
            INVALID_REQUEST,
            "A message must be a JSON object.",
        )));
    };
    let id = obj.get("id").cloned();
    let method = obj.get("method").and_then(Value::as_str);
    let (Some(id), Some(method)) = (id, method) else {
        // No id: a notification (or a response we never asked for). Nothing to answer.
        return match (obj.get("id"), obj.get("method")) {
            (Some(id), None) => {
                Step::Done(Some(error(id.clone(), INVALID_REQUEST, "Missing method.")))
            }
            _ => Step::Done(None),
        };
    };
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Step::Done(Some(error(id, INVALID_REQUEST, "jsonrpc must be \"2.0\".")));
    }
    let empty = Map::new();
    let params = obj
        .get("params")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    match method {
        "initialize" => Step::Done(Some(result(id, initialize(params)))),
        "ping" => Step::Done(Some(result(id, json!({})))),
        "tools/list" => Step::Done(Some(result(id, json!({ "tools": tools::definitions() })))),
        "tools/call" => call(data, id, params),
        _ => Step::Done(Some(error(
            id,
            METHOD_NOT_FOUND,
            &format!("Method `{method}` is not supported."),
        ))),
    }
}

fn call(data: &McpData, id: Value, params: &Map<String, Value>) -> Step {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return Step::Done(Some(error(id, INVALID_PARAMS, "`name` is required.")));
    };
    let empty = Map::new();
    let args = match params.get("arguments") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(o)) => o,
        Some(_) => {
            return Step::Done(Some(error(
                id,
                INVALID_PARAMS,
                "`arguments` must be an object.",
            )));
        }
    };
    let run =
        |f: fn(&McpData, &Map<String, Value>) -> Result<Value, snapfzz_shared_core::ApiError>| {
            let r = match f(data, args) {
                Ok(v) => tools::ok_result(v, None),
                Err(e) => tools::error_result(&e),
            };
            Step::Done(Some(result(id.clone(), r)))
        };
    match name {
        tools::LIST_RESOURCES => run(tools::list_resources),
        tools::LIST_ACTIONS => run(tools::list_actions),
        tools::GET_SCHEMA => run(tools::get_schema),
        tools::INVOKE => match tools::plan_invoke(data, args) {
            Ok(plan) => Step::Invoke { id, plan },
            Err(e) => Step::Done(Some(result(id, tools::error_result(&e)))),
        },
        other => Step::Done(Some(error(
            id,
            INVALID_PARAMS,
            &format!("Unknown tool `{other}`."),
        ))),
    }
}

/// The JSON-RPC answer to an `invoke_resource_action` once the gateway replied.
pub fn finish(id: Value, plan: &InvokePlan, reply: &tools::GatewayReply) -> Value {
    result(id, tools::invoke_result(plan, reply))
}

/// The answer to a call that could not reach the gateway.
pub fn finish_error(id: Value, e: &snapfzz_shared_core::ApiError) -> Value {
    result(id, tools::error_result(e))
}
