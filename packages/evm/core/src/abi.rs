//! ABI helpers shared by calldata encode, tx decode and Multicall3: parse a
//! function from a signature or JSON ABI, convert JSON ↔ ABI values, decode
//! calldata.
//!
//! JSON conventions (input and output): integers are decimal strings,
//! addresses are EIP-55 checksummed, bytes are 0x hex, tuples and arrays are
//! JSON arrays.

use crate::{errors, util};
use alloy_dyn_abi::{DynSolType, DynSolValue, JsonAbiExt, Specifier};
use alloy_json_abi::{Function, Param};
use alloy_primitives::{Address, FixedBytes, I256, U256};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use snapfzz_contracts::{Contract, evm};
use snapfzz_shared_core::{ApiError, ApiResult};

/// One decoded argument.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DecodedArg {
    /// Parameter name from the ABI, empty when the ABI has none.
    pub name: String,
    /// Canonical Solidity type, tuples written as `(t1,t2)`.
    #[serde(rename = "type")]
    pub ty: String,
    /// Value: integers as decimal strings, bytes as 0x hex, tuples and arrays as arrays.
    pub value: Value,
}

/// Calldata decoded against a function.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DecodedCall {
    /// First 4 bytes of the calldata.
    pub selector: String,
    /// Function name, when the selector matched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    /// Canonical signature, for example `transfer(address,uint256)`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Decoded arguments in order. Empty when the selector did not match.
    pub args: Vec<DecodedArg>,
    /// Where the function came from: `abi` (the ABI you sent) or `erc20` (built-in ERC-20 signatures).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_by: Option<String>,
}

/// Longest type or signature text accepted, in characters.
pub const MAX_TYPE_TEXT: usize = 4096;
/// Deepest nesting of arrays and tuples. Decoding and hashing recurse once per
/// level, and a Worker has a 1 MiB stack, so unbounded depth is a crash.
pub const MAX_TYPE_DEPTH: usize = 32;

fn too_complex(msg: impl Into<String>, field: &str) -> ApiError {
    ApiError::new(&errors::TYPE_TOO_COMPLEX, msg).with_field(field)
}

/// `Err` when the text is longer than [`MAX_TYPE_TEXT`].
pub fn check_type_text(field: &str, text: &str) -> ApiResult<()> {
    if text.len() > MAX_TYPE_TEXT {
        return Err(too_complex(
            format!("Type text is at most {MAX_TYPE_TEXT} characters."),
            field,
        ));
    }
    Ok(())
}

/// Whether `ty` nests deeper than `left` more levels. Stops at the limit, so it
/// never recurses deeper than the limit itself.
fn deeper_than(ty: &DynSolType, left: usize) -> bool {
    match ty {
        DynSolType::Array(inner) | DynSolType::FixedArray(inner, _) => {
            left == 0 || deeper_than(inner, left - 1)
        }
        DynSolType::Tuple(items) => left == 0 || items.iter().any(|t| deeper_than(t, left - 1)),
        DynSolType::CustomStruct { tuple, .. } => {
            left == 0 || tuple.iter().any(|t| deeper_than(t, left - 1))
        }
        _ => false,
    }
}

/// Parse a Solidity type with the text and depth limits.
pub fn parse_type(field: &str, text: &str) -> ApiResult<DynSolType> {
    check_type_text(field, text)?;
    let ty: DynSolType = text.parse().map_err(|e| {
        invalid_abi(format!(
            "Bad type `{}`: {e}",
            text.chars().take(80).collect::<String>()
        ))
        .with_field(field)
    })?;
    check_type_depth(field, &ty)?;
    Ok(ty)
}

pub fn check_type_depth(field: &str, ty: &DynSolType) -> ApiResult<()> {
    if deeper_than(ty, MAX_TYPE_DEPTH) {
        return Err(too_complex(
            format!("Types nest at most {MAX_TYPE_DEPTH} levels."),
            field,
        ));
    }
    Ok(())
}

/// Resolve a parameter's type, refusing text and nesting over the limits.
/// Text is checked before anything is built from it.
fn resolve_param(field: &str, p: &Param) -> ApiResult<DynSolType> {
    fn text(field: &str, p: &Param) -> ApiResult<()> {
        check_type_text(field, &p.ty)?;
        p.components.iter().try_for_each(|c| text(field, c))
    }
    text(field, p)?;
    let ty = p
        .resolve()
        .map_err(|e| invalid_abi(format!("Bad type: {e}")).with_field(field))?;
    check_type_depth(field, &ty)?;
    Ok(ty)
}

fn invalid_abi(msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::INVALID_ABI, msg)
}

/// Functions from a JSON ABI: an array of fragments, one fragment object, or
/// an artifact object with an `abi` array.
pub fn functions_from_abi(field: &str, abi: &Value) -> ApiResult<Vec<Function>> {
    let items: Vec<&Value> = match abi {
        Value::Array(a) => a.iter().collect(),
        Value::Object(m) => match m.get("abi") {
            Some(Value::Array(a)) => a.iter().collect(),
            _ => vec![abi],
        },
        Value::String(s) => {
            let parsed: Value = serde_json::from_str(s).map_err(|e| {
                invalid_abi(format!("ABI string is not JSON: {e}")).with_field(field)
            })?;
            return functions_from_abi(field, &parsed);
        }
        _ => {
            return Err(invalid_abi("ABI must be a JSON array or object.").with_field(field));
        }
    };
    let mut out = Vec::new();
    for item in items {
        let kind = item
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("function");
        if kind != "function" {
            continue;
        }
        let f: Function = serde_json::from_value(item.clone())
            .map_err(|e| invalid_abi(format!("Bad function fragment: {e}")).with_field(field))?;
        for p in &f.inputs {
            resolve_param(field, p)?;
        }
        out.push(f);
    }
    Ok(out)
}

/// A function from a human-readable signature: `transfer(address,uint256)` or
/// `function transfer(address to, uint256 amount) returns (bool)`.
pub fn function_from_signature(field: &str, sig: &str) -> ApiResult<Function> {
    check_type_text(field, sig)?;
    let f = Function::parse(sig.trim()).map_err(|e| {
        invalid_abi(format!(
            "Cannot parse signature: {}",
            e.to_string().chars().take(200).collect::<String>()
        ))
        .with_field(field)
    })?;
    for p in &f.inputs {
        resolve_param(field, p)?;
    }
    Ok(f)
}

/// Pick one function by name (or signature) from a list.
pub fn pick_function(field: &str, funcs: Vec<Function>, name: Option<&str>) -> ApiResult<Function> {
    let matches: Vec<Function> = match name {
        Some(n) if n.contains('(') => funcs.into_iter().filter(|f| f.signature() == n).collect(),
        Some(n) => funcs.into_iter().filter(|f| f.name == n).collect(),
        None => funcs,
    };
    match matches.len() {
        1 => matches.into_iter().next().ok_or_else(|| invalid_abi("No function.")),
        0 => Err(invalid_abi("No function with that name in the ABI.").with_field(field)),
        _ => Err(invalid_abi(
            "Several functions match. Set `function` to the name, or to the full signature for overloads.",
        )
        .with_field(field)),
    }
}

/// Canonical type of a parameter, tuples as `(t1,t2)`.
pub fn param_type(p: &Param) -> String {
    p.selector_type().into_owned()
}

/// JSON value → ABI value of type `ty`.
pub fn json_to_sol(ty: &DynSolType, v: &Value, field: &str) -> ApiResult<DynSolValue> {
    let mismatch = |want: &str| {
        ApiError::new(
            &errors::ABI_ARGS_MISMATCH,
            format!("Expected {want} for type {ty}."),
        )
        .with_field(field)
    };
    match ty {
        DynSolType::Bool => match v {
            Value::Bool(b) => Ok(DynSolValue::Bool(*b)),
            Value::String(s) if s == "true" || s == "false" => Ok(DynSolValue::Bool(s == "true")),
            _ => Err(mismatch("true or false")),
        },
        DynSolType::Uint(bits) => {
            let n = match v {
                Value::String(s) => util::u256(field, s)?,
                Value::Number(n) => U256::from(
                    n.as_u64()
                        .ok_or_else(|| mismatch("a non-negative integer"))?,
                ),
                _ => return Err(mismatch("an integer string")),
            };
            if *bits < 256 && n >= (U256::from(1) << *bits) {
                return Err(ApiError::new(
                    &errors::INVALID_NUMBER,
                    format!("Value does not fit in uint{bits}."),
                )
                .with_field(field));
            }
            Ok(DynSolValue::Uint(n, *bits))
        }
        DynSolType::Int(bits) => {
            let n = match v {
                Value::String(s) => util::i256(field, s)?,
                Value::Number(n) => {
                    I256::try_from(n.as_i64().ok_or_else(|| mismatch("an integer"))?)
                        .map_err(|_| mismatch("an integer"))?
                }
                _ => return Err(mismatch("an integer string")),
            };
            if *bits < 256 {
                let max = I256::from_raw((U256::from(1) << (*bits - 1)) - U256::from(1));
                let min = -max - I256::ONE;
                if n > max || n < min {
                    return Err(ApiError::new(
                        &errors::INVALID_NUMBER,
                        format!("Value does not fit in int{bits}."),
                    )
                    .with_field(field));
                }
            }
            Ok(DynSolValue::Int(n, *bits))
        }
        DynSolType::Address => match v {
            Value::String(s) => Ok(DynSolValue::Address(util::address(field, s)?)),
            _ => Err(mismatch("an address string")),
        },
        DynSolType::FixedBytes(n) => match v {
            Value::String(s) => {
                let b = util::hex_fixed(field, s, *n)?;
                let mut w = [0u8; 32];
                w[..*n].copy_from_slice(&b);
                Ok(DynSolValue::FixedBytes(FixedBytes(w), *n))
            }
            _ => Err(mismatch("0x hex")),
        },
        DynSolType::Function => match v {
            Value::String(s) => {
                let b = util::hex_fixed(field, s, 24)?;
                Ok(DynSolValue::Function(
                    alloy_primitives::Function::from_slice(&b),
                ))
            }
            _ => Err(mismatch("24 bytes of 0x hex")),
        },
        DynSolType::Bytes => match v {
            Value::String(s) => Ok(DynSolValue::Bytes(util::hex_bytes(field, s)?)),
            _ => Err(mismatch("0x hex")),
        },
        DynSolType::String => match v {
            Value::String(s) => Ok(DynSolValue::String(s.clone())),
            _ => Err(mismatch("a string")),
        },
        DynSolType::Array(inner) => match v {
            Value::Array(items) => Ok(DynSolValue::Array(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, x)| json_to_sol(inner, x, &format!("{field}[{i}]")))
                    .collect::<ApiResult<_>>()?,
            )),
            _ => Err(mismatch("an array")),
        },
        DynSolType::FixedArray(inner, len) => match v {
            Value::Array(items) if items.len() == *len => Ok(DynSolValue::FixedArray(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, x)| json_to_sol(inner, x, &format!("{field}[{i}]")))
                    .collect::<ApiResult<_>>()?,
            )),
            _ => Err(mismatch(&format!("an array of {len} items"))),
        },
        DynSolType::Tuple(types) => match v {
            Value::Array(items) if items.len() == types.len() => Ok(DynSolValue::Tuple(
                types
                    .iter()
                    .zip(items)
                    .enumerate()
                    .map(|(i, (t, x))| json_to_sol(t, x, &format!("{field}[{i}]")))
                    .collect::<ApiResult<_>>()?,
            )),
            _ => Err(mismatch(&format!("an array of {} items", types.len()))),
        },
        DynSolType::CustomStruct { .. } => Err(mismatch("a tuple")),
    }
}

/// ABI value → JSON.
pub fn sol_to_json(v: &DynSolValue) -> Value {
    match v {
        DynSolValue::Bool(b) => Value::Bool(*b),
        DynSolValue::Int(n, _) => Value::String(n.to_string()),
        DynSolValue::Uint(n, _) => Value::String(n.to_string()),
        DynSolValue::FixedBytes(w, n) => Value::String(util::hex0x(&w[..*n])),
        DynSolValue::Address(a) => Value::String(a.to_checksum(None)),
        DynSolValue::Function(f) => Value::String(util::hex0x(f.as_slice())),
        DynSolValue::Bytes(b) => Value::String(util::hex0x(b)),
        DynSolValue::String(s) => Value::String(s.clone()),
        DynSolValue::Array(items) | DynSolValue::FixedArray(items) | DynSolValue::Tuple(items) => {
            Value::Array(items.iter().map(sol_to_json).collect())
        }
        DynSolValue::CustomStruct {
            prop_names, tuple, ..
        } => Value::Object(
            prop_names
                .iter()
                .zip(tuple)
                .map(|(k, x)| (k.clone(), sol_to_json(x)))
                .collect(),
        ),
    }
}

/// Encode a call: selector + ABI-encoded arguments.
pub fn encode_call(f: &Function, args: &[Value], field: &str) -> ApiResult<Vec<u8>> {
    if args.len() != f.inputs.len() {
        return Err(ApiError::new(
            &errors::ABI_ARGS_MISMATCH,
            format!(
                "{} takes {} arguments, got {}.",
                f.signature(),
                f.inputs.len(),
                args.len()
            ),
        )
        .with_field(field));
    }
    let mut values = Vec::with_capacity(args.len());
    for (i, (p, a)) in f.inputs.iter().zip(args).enumerate() {
        let ty = resolve_param(field, p)?;
        values.push(json_to_sol(&ty, a, &format!("{field}[{i}]"))?);
    }
    f.abi_encode_input(&values).map_err(|e| {
        ApiError::new(&errors::ABI_ARGS_MISMATCH, format!("Cannot encode: {e}")).with_field(field)
    })
}

/// A function of a contract in `packages/contracts` (ADR-051), by canonical
/// signature. Internal types (`struct Multicall3.Call3[]`) are dropped, so
/// struct parameters encode from plain JSON arrays, as with a signature.
pub fn contract_function(c: &Contract, signature: &str) -> ApiResult<Function> {
    fn plain(p: &mut Param) {
        p.internal_type = None;
        p.components.iter_mut().for_each(plain);
    }
    let f = c
        .function(signature)
        .ok_or_else(|| ApiError::internal(format!("{} has no function {signature}.", c.id)))?;
    let mut f: Function = serde_json::from_str(f.json)
        .map_err(|e| ApiError::internal(format!("{} {signature}: {e}", c.id)))?;
    f.inputs.iter_mut().for_each(plain);
    f.outputs.iter_mut().for_each(plain);
    Ok(f)
}

/// The ERC-20 calls agents see most, used when no ABI is sent.
pub fn erc20_functions() -> Vec<Function> {
    [
        "transfer(address,uint256)",
        "approve(address,uint256)",
        "transferFrom(address,address,uint256)",
    ]
    .iter()
    .filter_map(|s| contract_function(&evm::ERC20, s).ok())
    .collect()
}

/// Decode calldata against the functions given. The selector must match one
/// of them; the rest must be a valid encoding of its inputs.
pub fn decode_call(
    funcs: &[Function],
    data: &[u8],
    matched_by: &str,
    field: &str,
) -> ApiResult<DecodedCall> {
    if data.len() < 4 {
        return Err(ApiError::new(
            &errors::CALLDATA_DECODE_FAILED,
            "Calldata is shorter than a 4-byte selector.",
        )
        .with_field(field));
    }
    let selector = util::hex0x(&data[..4]);
    let Some(f) = funcs.iter().find(|f| f.selector().as_slice() == &data[..4]) else {
        return Ok(DecodedCall {
            selector,
            function: None,
            signature: None,
            args: Vec::new(),
            matched_by: None,
        });
    };
    let values = f.abi_decode_input(&data[4..]).map_err(|e| {
        ApiError::new(
            &errors::CALLDATA_DECODE_FAILED,
            format!("Calldata does not decode as {}: {e}", f.signature()),
        )
        .with_field(field)
    })?;
    let args = f
        .inputs
        .iter()
        .zip(values.iter())
        .map(|(p, v)| DecodedArg {
            name: p.name.clone(),
            ty: param_type(p),
            value: sol_to_json(v),
        })
        .collect();
    Ok(DecodedCall {
        selector,
        function: Some(f.name.clone()),
        signature: Some(f.signature()),
        args,
        matched_by: Some(matched_by.to_string()),
    })
}

/// Short text for a decoded call, for example `transfer(to=0xAb…, value=1000)`.
pub fn call_text(c: &DecodedCall) -> String {
    match &c.function {
        Some(name) => {
            let args: Vec<String> = c
                .args
                .iter()
                .map(|a| {
                    let v = match &a.value {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    if a.name.is_empty() {
                        v
                    } else {
                        format!("{}={v}", a.name)
                    }
                })
                .collect();
            format!("{name}({})", args.join(", "))
        }
        None => format!("unknown function {}", c.selector),
    }
}

/// Address in checksummed form.
pub fn checksum(a: &Address) -> String {
    a.to_checksum(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn erc20_transfer_round_trip() {
        let f = function_from_signature("s", "transfer(address,uint256)").unwrap();
        let data = encode_call(
            &f,
            &[
                json!("0x000000000000000000000000000000000000dEaD"),
                json!("1000"),
            ],
            "args",
        )
        .unwrap();
        assert_eq!(util::hex0x(&data[..4]), "0xa9059cbb");
        let c = decode_call(&erc20_functions(), &data, "erc20", "data").unwrap();
        assert_eq!(c.function.as_deref(), Some("transfer"));
        assert_eq!(c.args[1].value, json!("1000"));
        assert_eq!(
            c.args[0].value,
            json!("0x000000000000000000000000000000000000dEaD")
        );
    }

    #[test]
    fn rejects_out_of_range() {
        let f = function_from_signature("s", "f(uint8,int8)").unwrap();
        assert_eq!(
            encode_call(&f, &[json!("256"), json!("0")], "args")
                .unwrap_err()
                .code(),
            "evm.invalid_number"
        );
        assert_eq!(
            encode_call(&f, &[json!("1"), json!("-129")], "args")
                .unwrap_err()
                .code(),
            "evm.invalid_number"
        );
        assert!(encode_call(&f, &[json!("255"), json!("-128")], "args").is_ok());
        assert_eq!(
            encode_call(&f, &[json!("1")], "args").unwrap_err().code(),
            "evm.abi_args_mismatch"
        );
    }
}
