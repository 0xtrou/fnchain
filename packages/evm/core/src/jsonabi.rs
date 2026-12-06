//! Reading a whole JSON ABI for the APIs that turn it into something else
//! (diagram, SDK). The call APIs read single functions through [`crate::abi`].

use crate::errors;
use alloy_json_abi::JsonAbi;
use serde_json::Value;
use snapfzz_shared_core::{ApiError, ApiResult};

/// Most ABI fragments one call reads.
pub const MAX_FRAGMENTS: usize = 2000;

fn bad(field: &str, msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::INVALID_ABI, msg).with_field(field)
}

/// Parse a JSON ABI: an array of fragments, an artifact object with an `abi`
/// array, or either of those as a JSON string.
pub fn parse(field: &str, abi: &Value) -> ApiResult<JsonAbi> {
    let items = match abi {
        Value::Array(_) => abi.clone(),
        Value::Object(m) => match m.get("abi") {
            Some(a @ Value::Array(_)) => a.clone(),
            _ => return Err(bad(field, "An ABI object needs an `abi` array.")),
        },
        Value::String(s) => {
            let v: Value = serde_json::from_str(s)
                .map_err(|e| bad(field, format!("ABI string is not JSON: {e}")))?;
            if matches!(v, Value::String(_)) {
                return Err(bad(field, "ABI must be a JSON array of fragments."));
            }
            return parse(field, &v);
        }
        _ => return Err(bad(field, "ABI must be a JSON array of fragments.")),
    };
    let n = items.as_array().map_or(0, Vec::len);
    if n == 0 {
        return Err(bad(field, "The ABI has no fragments."));
    }
    if n > MAX_FRAGMENTS {
        return Err(bad(
            field,
            format!("An ABI has at most {MAX_FRAGMENTS} fragments ({n} sent)."),
        ));
    }
    serde_json::from_value::<JsonAbi>(items)
        .map_err(|e| bad(field, format!("Cannot read the ABI: {e}")))
}

/// Whether `s` is a usable JavaScript or Solidity identifier.
pub fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    c.next()
        .is_some_and(|f| f.is_ascii_alphabetic() || f == '_' || f == '$')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_' || x == '$')
}
