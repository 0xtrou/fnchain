//! The four tools (ADR-022), in the order an agent uses them.

use crate::data::{Action, McpData, Resource, Ver};
use crate::errors;
use crate::search::{Query, vocab};
use fnchain_shared_core::catalog::{CHAINS, parse_major};
use fnchain_shared_core::credits::Credits;
use fnchain_shared_core::{ApiError, ErrorDef};
use serde_json::{Map, Value, json};

pub const LIST_RESOURCES: &str = "list_resources";
pub const LIST_ACTIONS: &str = "list_resource_actions";
pub const GET_SCHEMA: &str = "get_resource_action_schema";
pub const INVOKE: &str = "invoke_resource_action";

/// `tools/list`: exactly four tools, in a fixed order.
pub fn definitions() -> Value {
    let res = json!({ "type": "string", "description": "Resource name from list_resources: the API id without its last part.", "examples": ["evm.tx", "multi.chart"] });
    let act = json!({ "type": "string", "description": "Action name, the last part of the API id: `decode` in `evm.tx.decode`.", "examples": ["decode", "render"] });
    let ver = json!({ "type": ["integer", "string"], "description": "Major version to use, such as 1 (the Fnchain-Version header). Leave out for the default version.", "examples": [1] });
    json!([
        {
            "name": LIST_RESOURCES,
            "title": "List resources",
            "description": "Start here. Searches every live Fnchain API: functional blockchain APIs that decode, build, quote, verify and render (EVM, Solana, TON, Sui, Bitcoin). Nothing here holds keys or signs; transaction APIs return unsigned transactions. Pass `query` in plain words, such as \"decode a transaction\" or \"liquidation price\", to get the resources whose actions match, best first, each with its matching actions. Full-text: ids, names, descriptions, input fields, error codes and chain names (ethereum, btc) all match, with plurals and one typo allowed. Leave `query` out, or send `*`, to list every resource. Results are paged: `total` counts every match and `next_offset` is set when there is more. `local_tools` are free CLI tools, not callable here. Next: get_resource_action_schema for the action you want.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "What you want to do, in plain words. Leave out or `*` to list everything.", "examples": ["decode a transaction", "render a candlestick chart"] },
                "chain": { "type": "string", "description": "Keep one chain: evm, solana, ton, sui, bitcoin or multi. Names such as ethereum or btc work too.", "examples": ["evm"] },
                "offset": { "type": "integer", "minimum": 0, "description": "Skip this many resources: the `next_offset` of the previous page.", "examples": [50] },
                "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Resources per page, 1 to 100. Default 50." } },
                "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": LIST_ACTIONS,
            "title": "List resource actions",
            "description": "Lists every action of one resource with its API id, summary, tier, credits per call and live major versions. Use it to browse a resource; list_resources with a query already names the matching actions. Next: get_resource_action_schema.",
            "inputSchema": { "type": "object", "properties": { "resource": res }, "required": ["resource"], "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": GET_SCHEMA,
            "title": "Get action schema",
            "description": "Returns what you need to call one action right the first time: its input and output JSON Schema, a tested example (`example.input` is a valid payload), the credits per call, the version, and the error codes it can return. Free. Call it before invoke_resource_action.",
            "inputSchema": { "type": "object", "properties": { "resource": res, "action": act, "version": ver },
                "required": ["resource", "action"], "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": INVOKE,
            "title": "Invoke resource action",
            "description": "Calls one action with `payload`, as the signed-in account or API key. Uses the action's credits only when it succeeds; a failed call is free. Success: structuredContent is the API output and the text is its summary. Failure: isError is true and structuredContent is the error {code, message, fix, docs, retryable, field?, pay_url?}. Fix the named `field` and call again; retry the same call later only when `retryable` is true; when credits run out, give `pay_url` to a person, then call again once paid. `_meta` has the credits used and left, and `feedback_url`, a one-time link to report a wrong result for this exact call. Call get_resource_action_schema first.",
            "inputSchema": { "type": "object", "properties": { "resource": res, "action": act,
                "payload": { "type": "object", "description": "The action's input, matching the input schema from get_resource_action_schema. Its `example.input` is a valid payload.", "examples": [{ "tx": "0x02f8b4…" }] }, "version": ver },
                "required": ["resource", "action", "payload"], "additionalProperties": false },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true }
        }
    ])
}

/// The MCP tool result for an error: `isError` with the FR-GW-5 body.
pub fn error_result(e: &ApiError) -> Value {
    let structured = e.to_json(None).get("error").cloned().unwrap_or(Value::Null);
    json!({ "content": [{ "type": "text", "text": error_text(&structured) }], "isError": true, "structuredContent": structured })
}

/// One line an agent can act on from the text alone: code, message, field,
/// fix, retry rule, payment link and docs.
fn error_text(e: &Value) -> String {
    let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
    let mut out = format!(
        "Error `{}`: {}.",
        s("code"),
        s("message").trim_end_matches('.')
    );
    if !s("field").is_empty() {
        out.push_str(&format!(" Field: `{}`.", s("field")));
    }
    if !s("fix").is_empty() {
        out.push_str(&format!(" {}", s("fix")));
    }
    out.push_str(
        if e.get("retryable").and_then(Value::as_bool) == Some(true) {
            " Retryable: yes."
        } else {
            " Retryable: no, change the call first."
        },
    );
    if !s("pay_url").is_empty() {
        out.push_str(&format!(" Payment link for a person: {}", s("pay_url")));
    }
    if !s("docs").is_empty() {
        out.push_str(&format!(" Docs: {}", s("docs")));
    }
    out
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
        let found = data.index().search(&Query {
            text: name,
            kind: Some("api"),
            limit: 20,
            ..Default::default()
        });
        let mut near: Vec<String> = Vec::new();
        let by_search = found.hits.iter().map(|h| h.doc.resource().to_string());
        for r in by_search.chain(data.suggest(name).into_iter().map(str::to_string)) {
            if near.len() < 5 && !near.contains(&r) {
                near.push(r);
            }
        }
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

/// Most resources one `list_resources` page returns, and the default.
const PAGE_MAX: usize = 100;
const PAGE_DEFAULT: usize = 50;

fn count_arg(args: &Map<String, Value>, name: &str) -> Result<Option<usize>, ApiError> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_u64().map(|n| Some(n as usize)).ok_or_else(|| {
            args_err(
                name,
                &format!("`{name}` must be a whole number, 0 or more."),
            )
        }),
        Some(Value::String(s)) if s.trim().parse::<usize>().is_ok() => Ok(s.trim().parse().ok()),
        _ => Err(args_err(
            name,
            &format!("`{name}` must be a whole number, 0 or more."),
        )),
    }
}

/// `list_resources`: every resource, or the ones whose actions match `query`
/// (full-text search, `crate::search`). Paged with `offset`, never cut.
pub fn list_resources(data: &McpData, args: &Map<String, Value>) -> Result<Value, ApiError> {
    let query = text_arg(args, "query", false)?.filter(|q| *q != "*");
    let chain_arg = text_arg(args, "chain", false)?;
    let chain = match chain_arg {
        None => None,
        Some(c) => Some(vocab::chain_id(c).ok_or_else(|| {
            args_err("chain", "`chain` is one of evm, solana, ton, sui, bitcoin or multi (names such as ethereum or btc work too).")
        })?),
    };
    let offset = count_arg(args, "offset")?.unwrap_or(0);
    let limit = count_arg(args, "limit")?
        .unwrap_or(PAGE_DEFAULT)
        .clamp(1, PAGE_MAX);
    let entry = |r: &Resource| json!({ "name": r.name, "chain": r.chain(), "description": r.description, "actions": r.actions.len() });
    let mut local: Vec<Value> = Vec::new();
    let (rows, matched_actions, found) = match query {
        None => (
            data.in_chain(chain).map(entry).collect::<Vec<_>>(),
            None,
            None,
        ),
        Some(q) => {
            let f = data.index().search(&Query {
                text: q,
                chain,
                kind: None,
                offset: 0,
                limit: PAGE_MAX,
            });
            // Group the ranked actions by resource, best resource first.
            let mut order: Vec<&str> = Vec::new();
            let mut by_res: std::collections::HashMap<&str, Vec<Value>> =
                std::collections::HashMap::new();
            let mut n = 0;
            for h in &f.all {
                if h.doc.kind == "local" {
                    local.push(json!({ "id": h.doc.id, "command": h.doc.command, "summary": h.doc.summary, "docs": h.doc.docs }));
                    continue;
                }
                let Some(r) = data.resource(h.doc.resource()) else {
                    continue;
                };
                let Some(a) = r.actions.iter().find(|a| a.api_id == h.doc.id) else {
                    continue;
                };
                n += 1;
                if !by_res.contains_key(r.name.as_str()) {
                    order.push(r.name.as_str());
                }
                by_res.entry(r.name.as_str()).or_default().push(
                    json!({ "action": a.name, "api_id": a.api_id, "summary": a.summary, "matched": h.matched }),
                );
            }
            let rows = order
                .into_iter()
                .filter_map(|name| {
                    let r = data.resource(name)?;
                    let mut e = entry(r);
                    e["matches"] = json!(by_res.remove(name).unwrap_or_default());
                    Some(e)
                })
                .collect();
            (rows, Some(n), Some(f))
        }
    };
    let total = rows.len();
    let start = offset.min(total);
    let page: Vec<Value> = rows.into_iter().skip(start).take(limit).collect();
    let end = start + page.len();
    let mut out = json!({ "resources": page, "total": total, "offset": start, "limit": limit,
        "next_offset": (end < total).then_some(end) });
    if end < total {
        out["note"] = json!(format!(
            "Showing resources {} to {end} of {total}. Call again with offset {end} for more.",
            start + 1
        ));
    }
    if let Some(n) = matched_actions {
        out["matched_actions"] = json!(n);
    }
    if !local.is_empty() {
        out["local_tools"] = json!(local);
        out["local_tools_note"] = json!(
            "Local tools run free in the Fnchain CLI (npm i -g @fnchain/cli), not through invoke_resource_action."
        );
    }
    if total == 0 && local.is_empty() {
        let hint = found
            .as_ref()
            .and_then(|f| f.hint.clone())
            .unwrap_or_else(|| {
                "Nothing is live for this chain yet. Leave out `chain` to see every resource."
                    .into()
            });
        out["hint"] = json!(hint);
        if let Some(f) = &found
            && !f.suggestions.is_empty()
        {
            out["suggestions"] = json!(f.suggestions);
        }
    }
    Ok(out)
}

/// The text of a `list_resources` result: one line per resource and its matching actions.
pub fn list_text(v: &Value) -> String {
    let s = |x: &Value| x.as_str().unwrap_or("").to_string();
    let mut out = Vec::new();
    let total = v["total"].as_u64().unwrap_or(0);
    let shown = v["resources"].as_array().map_or(0, Vec::len);
    out.push(format!(
        "{total} resources{}.",
        if v["matched_actions"].is_u64() {
            format!(" match ({} actions)", v["matched_actions"])
        } else {
            String::new()
        }
    ));
    for r in v["resources"].as_array().into_iter().flatten() {
        match r["matches"].as_array() {
            Some(m) => {
                let acts: Vec<String> = m
                    .iter()
                    .map(|a| format!("{} ({})", s(&a["action"]), s(&a["summary"])))
                    .collect();
                out.push(format!("- {}: {}", s(&r["name"]), acts.join("; ")));
            }
            None => out.push(format!("- {}: {}", s(&r["name"]), s(&r["description"]))),
        }
    }
    if let Some(n) = v["next_offset"].as_u64() {
        out.push(format!(
            "Showing {shown} of {total}. Call again with offset {n} for more."
        ));
    }
    for t in v["local_tools"].as_array().into_iter().flatten() {
        out.push(format!(
            "- local tool {}: `{}` ({}). Free in the CLI, not callable here.",
            s(&t["id"]),
            s(&t["command"]),
            s(&t["summary"])
        ));
    }
    if v["hint"].is_string() {
        out.push(s(&v["hint"]));
    }
    if v["resources"].as_array().is_some_and(|r| !r.is_empty()) {
        out.push("Next: get_resource_action_schema with the resource and action.".into());
    }
    out.join("\n")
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
    /// Value of `Fnchain-Version` (the major), when the caller asked for one.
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
        json!({ "content": [{ "type": "text", "text": error_text(&structured) }], "isError": true, "structuredContent": structured })
    };
    res["_meta"] = meta;
    res
}
