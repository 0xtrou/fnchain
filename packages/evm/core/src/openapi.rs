//! `evm.abi.openapi`: turn a contract ABI into an OpenAPI 3.1 document and the
//! list of REST endpoints it describes. Pure. With `check_contract`, one
//! `eth_getCode` call confirms that the address holds code.

use crate::{abi, errors, node, util};
use alloy_json_abi::{Event, Function, Param, StateMutability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::{Api, Ctx};
use std::collections::BTreeMap;

const MAX_FUNCTIONS: usize = 500;
const MAX_EVENTS: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenApiInput {
    /// The contract ABI: a JSON array of fragments, or an artifact object with an `abi` array.
    pub abi: Value,
    /// Document title. Defaults to a name made from the address, or "Contract API".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Version of the generated API document. Default `1.0.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The contract's address. Added to the document so a client knows what the endpoints call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// The network the contract lives on, for example `evm:1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    /// Base URL of the server that will serve these endpoints. Added as `servers` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_url: Option<String>,
    /// Ask the node whether `address` holds code (`eth_getCode`). Needs `network` and `address`.
    #[serde(default)]
    pub check_contract: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Endpoint {
    pub method: String,
    pub path: String,
    pub operation_id: String,
    /// `read` for view and pure functions, `write` for functions that change state.
    pub kind: String,
    /// Canonical signature, for example `transfer(address,uint256)`.
    pub signature: String,
    /// 4-byte selector, 0x hex.
    pub selector: String,
    pub payable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContractCheck {
    pub network: String,
    pub address: String,
    /// Whether the address holds code.
    pub is_contract: bool,
    pub code_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OpenApiOutput {
    /// The OpenAPI 3.1 document.
    pub openapi: Value,
    pub endpoints: Vec<Endpoint>,
    /// Number of events described under `x-events`.
    pub event_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<ContractCheck>,
    pub summary: String,
}

fn too_complex(msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::TYPE_TOO_COMPLEX, msg).with_field("abi")
}

fn invalid(msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::INVALID_ABI, msg).with_field("abi")
}

fn string_schema(pattern: String, solidity: &str) -> Value {
    json!({ "type": "string", "pattern": pattern, "x-solidity-type": solidity })
}

fn int_bits(ty: &str, prefix: &str) -> ApiResult<u32> {
    let rest = &ty[prefix.len()..];
    if rest.is_empty() {
        return Ok(256);
    }
    match rest.parse::<u32>() {
        Ok(b) if (8..=256).contains(&b) && b % 8 == 0 => Ok(b),
        _ => Err(invalid(format!("`{ty}` is not a Solidity integer type."))),
    }
}

/// JSON Schema of a Solidity type: integers are decimal strings, bytes are 0x hex.
fn schema_for(p: &Param, depth: usize) -> ApiResult<Value> {
    if depth > abi::MAX_TYPE_DEPTH {
        return Err(too_complex(format!(
            "Types nest at most {} levels.",
            abi::MAX_TYPE_DEPTH
        )));
    }
    abi::check_type_text("abi", &p.ty)?;
    // Peel array suffixes from the right: `uint256[2][]` is an array of `uint256[2]`.
    let mut dims: Vec<Option<u64>> = Vec::new();
    let mut base = p.ty.as_str();
    while let Some(stripped) = base.strip_suffix(']') {
        let open = stripped
            .rfind('[')
            .ok_or_else(|| invalid(format!("`{}` has an unbalanced bracket.", p.ty)))?;
        let n = &stripped[open + 1..];
        dims.push(if n.is_empty() {
            None
        } else {
            Some(
                n.parse::<u64>()
                    .map_err(|_| invalid(format!("`{}` has a bad array length.", p.ty)))?,
            )
        });
        base = &stripped[..open];
        if dims.len() > abi::MAX_TYPE_DEPTH {
            return Err(too_complex("Arrays nest too deeply."));
        }
    }
    let mut schema = match base {
        "bool" => json!({ "type": "boolean", "x-solidity-type": "bool" }),
        "string" => json!({ "type": "string", "x-solidity-type": "string" }),
        "address" => string_schema("^0x[0-9a-fA-F]{40}$".into(), "address"),
        "bytes" => string_schema("^0x([0-9a-fA-F]{2})*$".into(), "bytes"),
        "function" => string_schema("^0x[0-9a-fA-F]{48}$".into(), "function"),
        "tuple" => tuple_schema(&p.components, depth + 1)?,
        t if t.starts_with("uint") => {
            int_bits(t, "uint")?;
            string_schema("^[0-9]+$".into(), t)
        }
        t if t.starts_with("int") => {
            int_bits(t, "int")?;
            string_schema("^-?[0-9]+$".into(), t)
        }
        t if t.starts_with("bytes") => match t[5..].parse::<usize>() {
            Ok(n) if (1..=32).contains(&n) => {
                string_schema(format!("^0x[0-9a-fA-F]{{{}}}$", n * 2), t)
            }
            _ => return Err(invalid(format!("`{t}` is not a Solidity bytes type."))),
        },
        t => return Err(invalid(format!("Unknown Solidity type `{t}`."))),
    };
    for dim in dims.iter().rev() {
        let mut a = json!({ "type": "array", "items": schema });
        if let Some(n) = dim {
            a["minItems"] = json!(n);
            a["maxItems"] = json!(n);
        }
        schema = a;
    }
    Ok(schema)
}

fn tuple_schema(components: &[Param], depth: usize) -> ApiResult<Value> {
    let (props, required) = object_of(components, depth, "arg")?;
    Ok(
        json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false }),
    )
}

/// Properties and required names for a list of parameters. Unnamed ones are `<fallback><index>`.
fn object_of(params: &[Param], depth: usize, fallback: &str) -> ApiResult<(Value, Vec<String>)> {
    let mut props = Map::new();
    let mut required = Vec::new();
    for (i, p) in params.iter().enumerate() {
        let mut name = if p.name.is_empty() {
            format!("{fallback}{i}")
        } else {
            p.name.clone()
        };
        while props.contains_key(&name) {
            name.push('_');
        }
        props.insert(name.clone(), schema_for(p, depth)?);
        required.push(name);
    }
    Ok((Value::Object(props), required))
}

/// The array of fragments in an ABI value.
fn fragments(abi: &Value) -> ApiResult<Vec<&Value>> {
    match abi {
        Value::Array(a) => Ok(a.iter().collect()),
        Value::Object(m) => match m.get("abi") {
            Some(Value::Array(a)) => Ok(a.iter().collect()),
            _ => Err(invalid("An ABI object needs an `abi` array.")),
        },
        _ => Err(invalid("ABI must be a JSON array of fragments.")),
    }
}

fn operation_ids(funcs: &[Function]) -> Vec<String> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for f in funcs {
        *count.entry(f.name.as_str()).or_default() += 1;
    }
    funcs
        .iter()
        .map(|f| {
            if count[f.name.as_str()] > 1 {
                format!(
                    "{}_{}",
                    f.name,
                    util::hex0x(f.selector().as_slice()).trim_start_matches("0x")
                )
            } else {
                f.name.clone()
            }
        })
        .collect()
}

fn operation(f: &Function, id: &str, read: bool) -> ApiResult<Value> {
    let (props, mut required) = object_of(&f.inputs, 1, "arg")?;
    let mut props = props;
    let payable = f.state_mutability == StateMutability::Payable;
    if payable && let Value::Object(m) = &mut props {
        m.insert("value".into(), string_schema("^[0-9]+$".into(), "uint256"));
        // `value` is optional: it defaults to 0.
        required.retain(|n| n != "value");
    }
    let body = json!({
        "required": true,
        "content": { "application/json": { "schema": {
            "type": "object", "properties": props, "required": required, "additionalProperties": false
        } } }
    });
    let ok = if read {
        let (out_props, out_req) = object_of(&f.outputs, 1, "output")?;
        json!({ "type": "object", "properties": out_props, "required": out_req })
    } else {
        json!({
            "type": "object",
            "description": "An unsigned transaction. Sign and send it with your wallet.",
            "properties": {
                "to": string_schema("^0x[0-9a-fA-F]{40}$".into(), "address"),
                "data": string_schema("^0x([0-9a-fA-F]{2})*$".into(), "bytes"),
                "value": string_schema("^[0-9]+$".into(), "uint256")
            },
            "required": ["to", "data", "value"]
        })
    };
    let op = json!({
        "operationId": id,
        "summary": f.signature(),
        "tags": [if read { "read" } else { "write" }],
        "x-solidity-selector": util::hex0x(f.selector().as_slice()),
        "x-state-mutability": mutability(f.state_mutability),
        "requestBody": body,
        "responses": {
            "200": { "description": if read { "Decoded return values." } else { "Unsigned transaction." },
                     "content": { "application/json": { "schema": ok } } },
            "400": { "description": "The arguments do not match the function." }
        }
    });
    Ok(op)
}

fn mutability(m: StateMutability) -> &'static str {
    match m {
        StateMutability::Pure => "pure",
        StateMutability::View => "view",
        StateMutability::NonPayable => "nonpayable",
        StateMutability::Payable => "payable",
    }
}

fn event_doc(e: &Event) -> ApiResult<Value> {
    let mut inputs = Vec::new();
    for i in &e.inputs {
        let p = Param {
            ty: i.ty.clone(),
            name: i.name.clone(),
            components: i.components.clone(),
            internal_type: None,
        };
        inputs.push(json!({
            "name": i.name, "type": i.ty, "indexed": i.indexed, "schema": schema_for(&p, 1)?
        }));
    }
    Ok(json!({
        "name": e.name,
        "signature": e.signature(),
        "topic0": util::hex0x(e.selector().as_slice()),
        "anonymous": e.anonymous,
        "inputs": inputs
    }))
}

pub async fn openapi(input: OpenApiInput, ctx: Ctx) -> ApiResult<OpenApiOutput> {
    let frags = fragments(&input.abi)?;
    let mut funcs: Vec<Function> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    for item in frags {
        match item
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("function")
        {
            "function" => {
                if funcs.len() >= MAX_FUNCTIONS {
                    return Err(too_complex(format!("At most {MAX_FUNCTIONS} functions.")));
                }
                funcs.push(
                    serde_json::from_value(item.clone())
                        .map_err(|e| invalid(format!("Bad function fragment: {e}")))?,
                );
            }
            "event" => {
                if events.len() >= MAX_EVENTS {
                    return Err(too_complex(format!("At most {MAX_EVENTS} events.")));
                }
                events.push(
                    serde_json::from_value(item.clone())
                        .map_err(|e| invalid(format!("Bad event fragment: {e}")))?,
                );
            }
            _ => {}
        }
    }
    if funcs.is_empty() {
        return Err(invalid("The ABI has no functions."));
    }
    let address = input
        .address
        .as_deref()
        .map(|a| util::address("address", a))
        .transpose()?
        .map(|a| abi::checksum(&a));
    if let Some(n) = input.network.as_deref() {
        node::check_network("network", n)?;
    }
    if input.check_contract && (address.is_none() || input.network.is_none()) {
        return Err(ApiError::invalid(
            "check_contract",
            "`check_contract` needs `network` and `address`.",
        ));
    }

    let ids = operation_ids(&funcs);
    let mut paths = Map::new();
    let mut endpoints = Vec::new();
    for (f, id) in funcs.iter().zip(&ids) {
        let read = matches!(
            f.state_mutability,
            StateMutability::View | StateMutability::Pure
        );
        let kind = if read { "read" } else { "write" };
        let path = format!("/{kind}/{id}");
        let op = operation(f, id, read)?;
        paths.insert(path.clone(), json!({ "post": op }));
        endpoints.push(Endpoint {
            method: "POST".into(),
            path,
            operation_id: id.clone(),
            kind: kind.into(),
            signature: f.signature(),
            selector: util::hex0x(f.selector().as_slice()),
            payable: f.state_mutability == StateMutability::Payable,
        });
    }
    let event_docs: Vec<Value> = events.iter().map(event_doc).collect::<ApiResult<_>>()?;
    let title = input.title.clone().unwrap_or_else(|| match &address {
        Some(a) => format!("Contract {a}"),
        None => "Contract API".into(),
    });
    let mut doc = json!({
        "openapi": "3.1.0",
        "info": {
            "title": title,
            "version": input.version.clone().unwrap_or_else(|| "1.0.0".into()),
            "description": "Generated from a contract ABI. Integers are decimal strings, bytes are 0x hex. `read` endpoints return decoded values; `write` endpoints return an unsigned transaction."
        },
        "tags": [{ "name": "read" }, { "name": "write" }],
        "paths": paths,
        "x-events": event_docs,
    });
    if let Some(u) = input.server_url.as_deref() {
        doc["servers"] = json!([{ "url": u }]);
    }
    if address.is_some() || input.network.is_some() {
        doc["x-contract"] = json!({ "address": address, "network": input.network });
    }

    let contract = match (input.check_contract, &address, input.network.as_deref()) {
        (true, Some(a), Some(n)) => {
            let v = ctx.rpc(n, "eth_getCode", json!([a, "latest"])).await?;
            let code = node::data("eth_getCode", &v)?;
            Some(ContractCheck {
                network: n.into(),
                address: a.clone(),
                is_contract: !code.is_empty(),
                code_bytes: code.len() as u64,
            })
        }
        _ => None,
    };
    let summary = match &contract {
        Some(c) if !c.is_contract => format!(
            "{} endpoints for {} functions, but {} holds no code on {}.",
            endpoints.len(),
            funcs.len(),
            c.address,
            c.network
        ),
        _ => format!(
            "{} REST endpoints for {} functions and {} events.",
            endpoints.len(),
            funcs.len(),
            events.len()
        ),
    };
    Ok(OpenApiOutput {
        openapi: doc,
        endpoints,
        event_count: events.len() as u64,
        contract,
        summary,
    })
}

/// `evm.abi.openapi` 1.0.0.
pub fn openapi_v1() -> Api {
    Api::builder::<OpenApiInput, OpenApiOutput>("evm.abi.openapi", "1.0.0")
        .summary("Turn a contract ABI into an OpenAPI document")
        .description("Builds an OpenAPI 3.1 document from a JSON ABI: one POST endpoint per function (`/read/<name>` for view and pure functions, `/write/<name>` for the rest, which returns an unsigned transaction), JSON Schemas for every argument and return value, and the events under `x-events`. Overloaded functions get their selector in the name. Pure; with `check_contract` it makes one eth_getCode call to confirm the address holds code.")
        .errors(&[
            &errors::INVALID_ABI,
            &errors::INVALID_ADDRESS,
            &errors::TYPE_TOO_COMPLEX,
            &errors::BAD_NODE_RESPONSE,
            &errors::INVALID_HEX,
            &errors::FORBIDDEN_SECRET,
        ])
        .vectors(include_str!("../../vectors/evm.abi.openapi.v1.json"))
        .handler_async(openapi)
}
