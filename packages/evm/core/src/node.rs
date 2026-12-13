//! Helpers for APIs that read a node through `Ctx::rpc` (ADR-017): check the
//! network name, read quantities and words out of JSON-RPC results, and fail
//! with one error when a node answers with an unexpected shape.

use crate::{errors, util};
use alloy_primitives::U256;
use fnchain_shared_core::{ApiError, ApiResult, networks};
use serde_json::Value;

/// A network must be one of the listed networks before it can name a secret.
pub fn check_network(field: &str, network: &str) -> ApiResult<()> {
    if networks::is_allowed(network) {
        Ok(())
    } else {
        Err(ApiError::invalid(
            field,
            "Unsupported network. Send one of the supported networks, for example `evm:1`.",
        ))
    }
}

fn bad(method: &str, what: &str) -> ApiError {
    ApiError::new(&errors::BAD_NODE_RESPONSE, format!("{method}: {what}"))
}

/// A JSON-RPC quantity (`0x1a`) as an integer.
pub fn quantity(method: &str, v: &Value) -> ApiResult<U256> {
    let s = v
        .as_str()
        .ok_or_else(|| bad(method, "result is not a string"))?;
    let h = s
        .strip_prefix("0x")
        .filter(|h| !h.is_empty() && h.len() <= 64 && h.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| bad(method, "result is not a hex quantity"))?;
    U256::from_str_radix(h, 16).map_err(|_| bad(method, "result is not a hex quantity"))
}

/// A JSON-RPC data result (`0x...`) as bytes.
pub fn data(method: &str, v: &Value) -> ApiResult<Vec<u8>> {
    let s = v
        .as_str()
        .ok_or_else(|| bad(method, "result is not a string"))?;
    util::hex_bytes("result", s).map_err(|_| bad(method, "result is not hex data"))
}

/// The `i`-th 32-byte word of an ABI-encoded result.
pub fn word(method: &str, bytes: &[u8], i: usize) -> ApiResult<U256> {
    bytes
        .get(i * 32..(i + 1) * 32)
        .map(U256::from_be_slice)
        .ok_or_else(|| bad(method, "result is shorter than the ABI says"))
}

/// `U256` as a decimal string, the form every amount takes on the wire.
pub fn dec(v: U256) -> String {
    v.to_string()
}

/// `U256` as a minimal JSON-RPC quantity (`0x0`, `0x1a`).
pub fn qty_hex(v: U256) -> String {
    format!("0x{v:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quantities_and_words() {
        assert_eq!(quantity("m", &json!("0x1a")).unwrap(), U256::from(26));
        for bad in [json!("1a"), json!("0x"), json!(5), json!("0xzz")] {
            assert_eq!(
                quantity("m", &bad).unwrap_err().code(),
                "evm.bad_node_response"
            );
        }
        assert_eq!(qty_hex(U256::ZERO), "0x0");
        assert_eq!(qty_hex(U256::from(255)), "0xff");
        let w = [vec![0u8; 31], vec![7u8]].concat();
        assert_eq!(word("m", &w, 0).unwrap(), U256::from(7));
        assert!(word("m", &w, 1).is_err());
    }

    #[test]
    fn network_names_are_listed() {
        assert!(check_network("network", "evm:10").is_ok());
        assert!(check_network("network", "bundler:evm:10").is_err());
    }
}
