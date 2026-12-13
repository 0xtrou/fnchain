//! JSON-RPC 2.0 over MCP's Streamable HTTP: `initialize`, `ping`,
//! `tools/list`, `tools/call`, `resources/list`, `resources/read`,
//! `resources/templates/list`, and the Skills extension's `skills/list` and
//! `skills/get` (ADR-034). The server is stateless: no session id, no
//! server-initiated messages. Everything but `invoke_resource_action` answers
//! from compiled-in data.

use crate::data::McpData;
use crate::tools::{self, InvokePlan};
use crate::{resources, skills};
use fnchain_shared_core::ApiError;
use serde_json::{Map, Value, json};

/// Newest first.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
/// MCP 2025-11-25: `resources/read` for a URI the server does not serve.
pub const RESOURCE_NOT_FOUND: i64 = -32002;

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

/// A JSON-RPC error that carries a registered error (ADR-020) in `data.error`.
fn api_error(id: Value, code: i64, e: &ApiError, uri: Option<&str>) -> Value {
    let mut data = e.to_json(None);
    if let Some(uri) = uri {
        data["uri"] = json!(uri);
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": e.message, "data": data } })
}

fn result(id: Value, r: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": r })
}

const INSTRUCTIONS: &str = "Fnchain: small functional blockchain APIs (input to output). Call list_resources first (pass `query` to search), then list_resource_actions, then get_resource_action_schema, then invoke_resource_action. Calls use credits; failed calls cost nothing. Nothing here signs: transaction APIs return unsigned transactions. Read-only resources: fnchain://catalog, fnchain://api/<api-id>, fnchain://pricing, fnchain://errors. Workflow skill: skill://fnchain/SKILL.md.";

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
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false },
            "extensions": { skills::EXTENSION: skills::settings() },
        },
        "serverInfo": { "name": "fnchain", "title": "Fnchain", "version": fnchain_shared_core::VERSION },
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
        "resources/list" => {
            match resources::list(data, params.get("cursor"), resources::PAGE_SIZE) {
                Ok(r) => Step::Done(Some(result(id, r))),
                Err(e) => Step::Done(Some(api_error(id, INVALID_PARAMS, &e, None))),
            }
        }
        "resources/read" => read(data, id, params),
        "resources/templates/list" => Step::Done(Some(result(id, resources::templates()))),
        "skills/list" => match params.get("cursor") {
            None | Some(Value::Null) => Step::Done(Some(result(id, skills::list()))),
            Some(_) => Step::Done(Some(api_error(
                id,
                INVALID_PARAMS,
                &ApiError::of(&crate::errors::INVALID_CURSOR),
                None,
            ))),
        },
        "skills/get" => {
            let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
            match skills::get(uri) {
                Some(r) => Step::Done(Some(result(id, r))),
                // SEP-2640: an unknown skill is Invalid params.
                None => Step::Done(Some(api_error(
                    id,
                    INVALID_PARAMS,
                    &resources::unknown_uri(uri),
                    Some(uri),
                ))),
            }
        }
        _ => Step::Done(Some(error(
            id,
            METHOD_NOT_FOUND,
            &format!("Method `{method}` is not supported."),
        ))),
    }
}

fn read(data: &McpData, id: Value, params: &Map<String, Value>) -> Step {
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return Step::Done(Some(error(id, INVALID_PARAMS, "`uri` is required.")));
    };
    match resources::read(data, uri) {
        Ok(r) => Step::Done(Some(result(id, r))),
        Err(e) => Step::Done(Some(api_error(id, RESOURCE_NOT_FOUND, &e, Some(uri)))),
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
        |f: fn(&McpData, &Map<String, Value>) -> Result<Value, fnchain_shared_core::ApiError>| {
            let r = match f(data, args) {
                Ok(v) => tools::ok_result(v, None),
                Err(e) => tools::error_result(&e),
            };
            Step::Done(Some(result(id.clone(), r)))
        };
    match name {
        tools::LIST_RESOURCES => Step::Done(Some(result(
            id,
            match tools::list_resources(data, args) {
                Ok(v) => {
                    let text = tools::list_text(&v);
                    tools::ok_result(v, Some(text))
                }
                Err(e) => tools::error_result(&e),
            },
        ))),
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
pub fn finish_error(id: Value, e: &fnchain_shared_core::ApiError) -> Value {
    result(id, tools::error_result(e))
}
