//! The four tools (ADR-022), in the order an agent uses them.

use crate::data::{Action, McpData, Resource, Ver, search};
use crate::errors;
use serde_json::{Map, Value, json};
use snapfzz_shared_core::catalog::{CHAINS, parse_major};
use snapfzz_shared_core::credits::Credits;
use snapfzz_shared_core::{ApiError, ErrorDef};

pub const LIST_RESOURCES: &str = "list_resources";
pub const LIST_ACTIONS: &str = "list_resource_actions";
pub const GET_SCHEMA: &str = "get_resource_action_schema";
pub const INVOKE: &str = "invoke_resource_action";

/// Most resources `list_resources` returns for a query.
const SEARCH_LIMIT: usize = 20;

/// `tools/list`: exactly four tools, in a fixed order.
pub fn definitions() -> Value {
    let res = json!({ "type": "string", "description": "Resource name, for example `evm.tx`." });
    let act = json!({ "type": "string", "description": "Action name, the last part of the API id: `decode` in `evm.tx.decode`." });
    let ver = json!({ "type": ["integer", "string"], "description": "Major version, for example 1. Leave out for the default version." });
    json!([
        {
            "name": LIST_RESOURCES,
            "title": "List resources",
            "description": "Start here. Lists the resource groups of Snapfzz (functional blockchain APIs such as `evm.tx`). Pass `query` to rank them by what you want to do, for example \"decode a transaction\", and `chain` to keep one chain (`evm`). Next: list_resource_actions.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "What you want to do, in plain words." },
                "chain": { "type": "string", "description": "Keep one chain: evm, solana, ton, sui, bitcoin or multi." } },
                "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": LIST_ACTIONS,
            "title": "List resource actions",
            "description": "Lists the actions of one resource with their tier, credits and live versions. Next: get_resource_action_schema.",
            "inputSchema": { "type": "object", "properties": { "resource": res }, "required": ["resource"], "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": GET_SCHEMA,
            "title": "Get action schema",
            "description": "Returns the input and output JSON Schema, a tested example, the credits and the error codes of one action. Call this before invoke_resource_action so the payload is right the first time.",
            "inputSchema": { "type": "object", "properties": { "resource": res, "action": act, "version": ver },
                "required": ["resource", "action"], "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": INVOKE,
            "title": "Invoke resource action",
            "description": "Calls one action with `payload`, as the signed-in account or key. Costs the action's credits; a failed call costs nothing. Returns the API output as structuredContent. `_meta.feedback_url` takes a one-time bug or wrong-result report for this exact call. Call get_resource_action_schema first.",
            "inputSchema": { "type": "object", "properties": { "resource": res, "action": act,
                "payload": { "type": "object", "description": "The action's input, as described by its input schema." }, "version": ver },
                "required": ["resource", "action", "payload"], "additionalProperties": false },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true }
        }
    ])
}

/// The MCP tool result for an error: `isError` with the FR-GW-5 body.
pub fn error_result(e: &ApiError) -> Value {
    let text = format!("{} {}", e.message, e.def.fix);
    let structured = e.to_json(None).get("error").cloned().unwrap_or(Value::Null);
    json!({ "content": [{ "type": "text", "text": text }], "isError": true, "structuredContent": structured })
}

/// The MCP tool result for a success.
pub fn ok_result(structured: Value, text: Option<String>) -> Value {
    let text = text.unwrap_or_else(|| structured.to_string());
    json!({ "content": [{ "type": "text", "text": text }], "structuredContent": structured })
}

fn args_err(field: &str, message: &str) -> ApiError {
    ApiError::new(&errors::INVALID_ARGUMENTS, message.to_string()).with_field(field)
}

fn text_arg<'a>(
    args: &'a Map<String, Value>,
    name: &str,
    required: bool,
) -> Result<Option<&'a str>, ApiError> {
    match args.get(name) {
        None | Some(Value::Null) if !required => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.trim())),
        _ => Err(args_err(
            name,
            &format!("`{name}` must be a non-empty string."),
        )),
    }
}

fn need<'a>(args: &'a Map<String, Value>, name: &str) -> Result<&'a str, ApiError> {
    text_arg(args, name, true)?.ok_or_else(|| args_err(name, &format!("`{name}` is required.")))
}

fn unknown(def: &'static ErrorDef, message: String, near: Vec<String>) -> ApiError {
    let e = ApiError::new(def, message);
    if near.is_empty() {
        e
    } else {
        e.with("did_you_mean", json!(near))
    }
}

fn find_resource<'a>(data: &'a McpData, name: &str) -> Result<&'a Resource, ApiError> {
    data.resource(name).ok_or_else(|| {
        let near = data.suggest(name).into_iter().map(str::to_string).collect();
        unknown(
            &errors::UNKNOWN_RESOURCE,
            format!("No resource named `{name}`."),
            near,
        )
    })
}

fn find_action<'a>(r: &'a Resource, name: &str) -> Result<&'a Action, ApiError> {
    r.action(name).ok_or_else(|| {
        let near = r.actions.iter().map(|a| a.name.clone()).collect();
        unknown(
            &errors::UNKNOWN_ACTION,
            format!("`{}` has no action `{name}`.", r.name),
            near,
        )
    })
}

/// `version` as a major: `2`, `"2"`, `"v2"` or `"2.0.0"`; `None` for the default.
fn requested_major(args: &Map<String, Value>) -> Result<Option<u32>, ApiError> {
    let bad = || args_err("version", "`version` is a major number such as 1.");
    match args.get("version") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(bad),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => parse_major(s.trim()).map(Some).ok_or_else(bad),
        _ => Err(bad()),
    }
}

fn pick_version(a: &Action, major: Option<u32>) -> Result<&Ver, ApiError> {
    match major {
        Some(m) => a.version(m).ok_or_else(|| {
            unknown(
                &errors::UNKNOWN_VERSION,
                format!("`{}` has no live version {m}.", a.api_id),
                a.majors().iter().map(u32::to_string).collect(),
            )
        }),
        None => a.default_version().ok_or_else(|| {
            unknown(
                &errors::UNKNOWN_VERSION,
                format!("`{}` has no live version.", a.api_id),
                vec![],
            )
        }),
    }
}

fn endpoint(a: &Action) -> String {
    format!("{} {}", a.method, a.path)
}

/// `list_resources`.
pub fn list_resources(data: &McpData, args: &Map<String, Value>) -> Result<Value, ApiError> {
    let query = text_arg(args, "query", false)?;
    let chain = text_arg(args, "chain", false)?;
    let entry = |r: &Resource| json!({ "name": r.name, "chain": r.chain(), "description": r.description, "actions": r.actions.len() });
    let resources: Vec<Value> = match query {
        Some(q) => search(data, q, chain, SEARCH_LIMIT)
            .into_iter()
            .map(|h| {
                let mut e = entry(h.resource);
                e["matches"] = h
                    .actions
                    .iter()
                    .take(10)
                    .map(|(a, _)| json!({ "action": a.name, "api_id": a.api_id, "summary": a.summary }))
                    .collect();
                e
            })
            .collect(),
        None => data.in_chain(chain).map(entry).collect(),
    };
    Ok(json!({ "resources": resources }))
}

/// `list_resource_actions`.
pub fn list_actions(data: &McpData, args: &Map<String, Value>) -> Result<Value, ApiError> {
    let r = find_resource(data, need(args, "resource")?)?;
    let actions: Vec<Value> = r
        .actions
        .iter()
        .map(|a| {
            let d = a.default_version();
            json!({ "name": a.name, "api_id": a.api_id, "summary": a.summary,
                "tier": d.map(|v| v.credit_tier.as_str()), "credits": d.and_then(|v| v.credits),
                "default_version": a.default_major, "versions": a.majors() })
        })
        .collect();
    Ok(json!({ "resource": r.name, "actions": actions }))
}

/// `get_resource_action_schema`.
pub fn get_schema(data: &McpData, args: &Map<String, Value>) -> Result<Value, ApiError> {
    let r = find_resource(data, need(args, "resource")?)?;
    let a = find_action(r, need(args, "action")?)?;
    let v = pick_version(a, requested_major(args)?)?;
    Ok(json!({
        "api_id": a.api_id, "endpoint": endpoint(a), "method": a.method, "path": a.path,
        "version": v.version, "major": v.major, "status": v.status,
        "default_version": a.default_major, "versions": a.majors(),
        "summary": a.summary, "description": a.description,
        "input_schema": v.input_schema, "output_schema": v.output_schema, "example": v.example,
        "credit_tier": v.credit_tier, "credits": v.credits, "errors": v.errors,
        "deprecated_at": v.deprecated_at, "sunset_at": v.sunset_at,
    }))
}

/// A normal API call to make through the gateway.
#[derive(Debug, Clone, PartialEq)]
pub struct InvokePlan {
    pub api_id: String,
    pub method: String,
    /// Path and query, for example `/v1/evm/tx/decode`.
    pub path: String,
    /// Value of `Snapfzz-Version` (the major), when the caller asked for one.
    pub version: Option<String>,
    pub body: Option<Value>,
}

fn query_value(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Resolve the arguments of `invoke_resource_action` into the HTTP call.
/// `{chain}` in a path is filled from `payload.chain`.
pub fn plan_invoke(data: &McpData, args: &Map<String, Value>) -> Result<InvokePlan, ApiError> {
    let r = find_resource(data, need(args, "resource")?)?;
    let a = find_action(r, need(args, "action")?)?;
    let major = requested_major(args)?;
    pick_version(a, major)?;
    let payload = match args.get("payload") {
        Some(Value::Object(o)) => o.clone(),
        None | Some(Value::Null) => Map::new(),
        _ => return Err(args_err("payload", "`payload` must be a JSON object.")),
    };
    let mut path = a.path.clone();
    if path.contains("{chain}") {
        let chain = payload
            .get("chain")
            .and_then(Value::as_str)
            .filter(|c| CHAINS.contains(c))
            .ok_or_else(|| {
                args_err(
                    "payload.chain",
                    "`payload.chain` must be one of evm, solana, ton, sui, bitcoin.",
                )
            })?;
        path = path.replace("{chain}", chain);
    }
    let method = a.method.to_ascii_uppercase();
    let (path, body) = if method == "GET" {
        let q: Vec<String> = payload
            .iter()
            .filter_map(|(k, v)| query_value(v).map(|v| format!("{}={}", encode(k), encode(&v))))
            .collect();
        let path = if q.is_empty() {
            path
        } else {
            format!("{path}?{}", q.join("&"))
        };
        (path, None)
    } else {
        (path, Some(Value::Object(payload)))
    };
    Ok(InvokePlan {
        api_id: a.api_id.clone(),
        method,
        path,
        version: major.map(|m| m.to_string()),
        body,
    })
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// What the gateway answered.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatewayReply {
    pub status: u16,
    pub body: Value,
    pub request_id: Option<String>,
    pub api_version: Option<String>,
    pub credits_used: Option<String>,
    pub credits_remaining: Option<String>,
    pub feedback_url: Option<String>,
    pub deprecation: Option<String>,
    pub sunset: Option<String>,
}

/// An `X-Credits-*` header as a credit string (`"0.001"`), or null.
fn credits_or_null(v: &Option<String>) -> Value {
    v.as_deref()
        .and_then(Credits::parse)
        .map_or(Value::Null, |c| json!(c))
}

/// Turn the gateway's answer into the tool result (ADR-022 §1, ADR-026):
/// `structuredContent` is the API JSON, `content[0].text` its `summary` when it
/// has one, and `_meta` carries the feedback URL and the credits headers.
pub fn invoke_result(plan: &InvokePlan, reply: &GatewayReply) -> Value {
    let ok = (200..300).contains(&reply.status);
    let feedback = reply.feedback_url.clone().or_else(|| {
        reply
            .body
            .pointer("/error/feedback_url")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let mut meta = json!({
        "api_id": plan.api_id, "status": reply.status, "request_id": reply.request_id,
        "api_version": reply.api_version, "credits_used": credits_or_null(&reply.credits_used),
        "credits_remaining": credits_or_null(&reply.credits_remaining), "feedback_url": feedback,
    });
    for (k, v) in [
        ("deprecation", &reply.deprecation),
        ("sunset", &reply.sunset),
    ] {
        if let Some(v) = v {
            meta[k] = json!(v);
        }
    }
    let mut res = if ok {
        let text = reply
            .body
            .get("summary")
            .and_then(Value::as_str)
            .map(str::to_string);
        ok_result(reply.body.clone(), text)
    } else {
        let msg = reply
            .body
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("The call failed.");
        let fix = reply
            .body
            .pointer("/error/fix")
            .and_then(Value::as_str)
            .unwrap_or("");
        // The error object itself (type, code, message, fix, docs, pay_url, …), flat (ADR-022).
        let structured = reply.body.get("error").cloned().unwrap_or_else(
            || json!({ "type": "upstream_unavailable", "code": "upstream_unavailable", "message": msg, "fix": fix }),
        );
        json!({ "content": [{ "type": "text", "text": format!("{msg} {fix}").trim() }], "isError": true, "structuredContent": structured })
    };
    res["_meta"] = meta;
    res
}
