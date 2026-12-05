//! `evm.calldata.encode`: function signature or JSON ABI + JSON arguments →
//! calldata.

use crate::errors;
use crate::{abi, util};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EncodeInput {
    /// Human-readable signature, for example `transfer(address,uint256)` or `function transfer(address to, uint256 amount)`. Send this or `abi`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// JSON ABI (array, one fragment, or an artifact with `abi`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abi: Option<Value>,
    /// Function to call when `abi` has more than one: the name, or the full signature for overloads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    /// One JSON value per input: integers as strings (decimal or 0x hex), addresses and bytes as 0x hex, bools, strings, and tuples or arrays as JSON arrays.
    #[serde(default)]
    pub args: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EncodeOutput {
    /// Selector + ABI-encoded arguments, 0x hex.
    pub calldata: String,
    /// First 4 bytes of keccak256(signature).
    pub selector: String,
    /// Canonical signature.
    pub signature: String,
    pub summary: String,
}

pub fn encode(input: EncodeInput) -> ApiResult<EncodeOutput> {
    let f = match (&input.signature, &input.abi) {
        (Some(sig), None) => abi::function_from_signature("signature", sig)?,
        (None, Some(a)) => {
            let funcs = abi::functions_from_abi("abi", a)?;
            abi::pick_function("function", funcs, input.function.as_deref())?
        }
        _ => {
            return Err(ApiError::invalid(
                "signature",
                "Send exactly one of `signature` or `abi`.",
            ));
        }
    };
    let data = abi::encode_call(&f, &input.args, "args")?;
    let signature = f.signature();
    Ok(EncodeOutput {
        calldata: util::hex0x(&data),
        selector: util::hex0x(f.selector().as_slice()),
        summary: format!(
            "Calldata for {signature}: {} bytes, selector {}.",
            data.len(),
            util::hex0x(f.selector().as_slice())
        ),
        signature,
    })
}

/// `evm.calldata.encode` 1.0.0.
pub fn encode_v1() -> Api {
    Api::builder::<EncodeInput, EncodeOutput>("evm.calldata.encode", "1.0.0")
        .summary("Encode a function call from JSON")
        .description("Builds calldata from a function signature or JSON ABI and JSON arguments. Integers are decimal strings, addresses and bytes are 0x hex, tuples and arrays are JSON arrays. Returns the selector and the canonical signature too.")
        .errors(&[
            &errors::INVALID_ABI,
            &errors::TYPE_TOO_COMPLEX,
            &errors::ABI_ARGS_MISMATCH,
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_NUMBER,
            &errors::FORBIDDEN_SECRET,
        ])
        .vectors(include_str!("../../vectors/evm.calldata.encode.v1.json"))
        .handler(encode)
}
