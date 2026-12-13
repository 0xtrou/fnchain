//! Input parsing shared by every EVM API: hex, addresses, integers, the
//! private-key guard (ADR-006) and JSON shape errors with the field name.

use crate::errors;
use alloy_primitives::{Address, B256, I256, U256};
use fnchain_shared_core::{ApiError, ApiResult, codes};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Deserialize an API input. Shape errors become `invalid_input` with the
/// field that failed when it can be told.
pub fn parse_input<T: DeserializeOwned>(input: Value) -> ApiResult<T> {
    serde_path_to_error::deserialize::<_, T>(input).map_err(|e| {
        let path = e.path().to_string();
        let inner = e.into_inner().to_string();
        let named = backtick_name(&inner, "missing field `")
            .or_else(|| backtick_name(&inner, "unknown field `"));
        let field = match (named, path.as_str()) {
            (Some(n), "." | "") => n,
            (Some(n), p) => format!("{p}.{n}"),
            (None, p) => p.to_string(),
        };
        let err = ApiError::new(&codes::INVALID_INPUT, format!("Invalid input: {inner}"));
        if field.is_empty() || field == "." {
            err
        } else {
            err.with_field(field)
        }
    })
}

fn backtick_name(msg: &str, prefix: &str) -> Option<String> {
    let rest = msg.split(prefix).nth(1)?;
    Some(rest.split('`').next()?.to_string())
}

/// Serialize an API output.
pub fn to_output<T: Serialize>(out: &T) -> ApiResult<Value> {
    serde_json::to_value(out).map_err(|e| ApiError::internal(format!("output: {e}")))
}

/// `0x`-prefixed hex to bytes. `0x` alone is empty.
pub fn hex_bytes(field: &str, s: &str) -> ApiResult<Vec<u8>> {
    let body = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"));
    let Some(body) = body else {
        return Err(
            ApiError::new(&errors::INVALID_HEX, "Hex must start with 0x.").with_field(field),
        );
    };
    if body.len() % 2 != 0 {
        return Err(
            ApiError::new(&errors::INVALID_HEX, "Hex has an odd number of digits.")
                .with_field(field),
        );
    }
    alloy_primitives::hex::decode(body).map_err(|_| {
        ApiError::new(
            &errors::INVALID_HEX,
            "Hex has a character that is not 0-9 or a-f.",
        )
        .with_field(field)
    })
}

/// Exactly `n` bytes of hex.
pub fn hex_fixed(field: &str, s: &str, n: usize) -> ApiResult<Vec<u8>> {
    let b = hex_bytes(field, s)?;
    if b.len() != n {
        return Err(ApiError::new(
            &errors::INVALID_HEX,
            format!("Expected {n} bytes, got {}.", b.len()),
        )
        .with_field(field));
    }
    Ok(b)
}

pub fn b256(field: &str, s: &str) -> ApiResult<B256> {
    Ok(B256::from_slice(&hex_fixed(field, s, 32)?))
}

/// `0x` + lowercase hex.
pub fn hex0x(b: &[u8]) -> String {
    format!("0x{}", alloy_primitives::hex::encode(b))
}

/// A 20-byte address. A 32-byte value here is refused as a possible private
/// key (ADR-006). Mixed case must match EIP-55.
pub fn address(field: &str, s: &str) -> ApiResult<Address> {
    reject_key_like(field, s, &[20])?;
    let body = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .ok_or_else(|| {
            ApiError::new(&errors::INVALID_ADDRESS, "Address must start with 0x.").with_field(field)
        })?;
    if body.len() != 40 || !body.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(ApiError::new(
            &errors::INVALID_ADDRESS,
            "Address must be 40 hex digits after 0x.",
        )
        .with_field(field));
    }
    let mixed = body.bytes().any(|c| c.is_ascii_lowercase())
        && body.bytes().any(|c| c.is_ascii_uppercase());
    if mixed {
        return Address::parse_checksummed(s, None).map_err(|_| {
            ApiError::new(
                &errors::INVALID_ADDRESS,
                "Mixed-case address does not match its EIP-55 checksum.",
            )
            .with_field(field)
        });
    }
    let bytes = hex_fixed(field, s, 20)?;
    Ok(Address::from_slice(&bytes))
}

/// Refuse a value that has the shape of a private key (32 bytes of hex, with or
/// without 0x) in a field whose valid lengths in bytes are `allowed`.
pub fn reject_key_like(field: &str, s: &str, allowed: &[usize]) -> ApiResult<()> {
    let body = s.strip_prefix("0x").unwrap_or(s);
    if body.len() == 64 && !allowed.contains(&32) && body.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(ApiError::new(
            &errors::FORBIDDEN_SECRET,
            "This field holds 32 bytes, the size of a private key. Send the public value instead.",
        )
        .with_field(field));
    }
    Ok(())
}

/// Refuse any string in the input that looks like a BIP-39 recovery phrase:
/// 12 to 24 lowercase words (a multiple of 3), each 3 to 8 letters.
pub fn reject_mnemonics(v: &Value, path: &str) -> ApiResult<()> {
    match v {
        Value::String(s) if looks_like_mnemonic(s) => Err(ApiError::new(
            &errors::FORBIDDEN_SECRET,
            "This text has the shape of a recovery phrase. Never send seed words to any API.",
        )
        .with_field(if path.is_empty() { "input" } else { path })),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .try_for_each(|(i, x)| reject_mnemonics(x, &format!("{path}[{i}]"))),
        Value::Object(m) => m.iter().try_for_each(|(k, x)| {
            let p = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}.{k}")
            };
            reject_mnemonics(x, &p)
        }),
        _ => Ok(()),
    }
}

fn looks_like_mnemonic(s: &str) -> bool {
    let words: Vec<&str> = s.split_whitespace().collect();
    let n = words.len();
    (12..=24).contains(&n)
        && n.is_multiple_of(3)
        && words
            .iter()
            .all(|w| (3..=8).contains(&w.len()) && w.bytes().all(|c| c.is_ascii_lowercase()))
}

/// Unsigned integer from a decimal string or `0x` hex string.
pub fn u256(field: &str, s: &str) -> ApiResult<U256> {
    let bad = || {
        ApiError::new(
            &errors::INVALID_NUMBER,
            "Expected a non-negative integer as a decimal string or 0x hex that fits in 256 bits.",
        )
        .with_field(field)
    };
    if let Some(h) = s.strip_prefix("0x") {
        if h.is_empty() || h.len() > 64 || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad());
        }
        return U256::from_str_radix(h, 16).map_err(|_| bad());
    }
    if s.is_empty() || s.len() > 78 || !s.bytes().all(|c| c.is_ascii_digit()) {
        return Err(bad());
    }
    U256::from_str_radix(s, 10).map_err(|_| bad())
}

/// Signed integer from a decimal string (optional leading `-`) or `0x` hex
/// (two's complement is not accepted: hex is read as a non-negative value).
pub fn i256(field: &str, s: &str) -> ApiResult<I256> {
    let bad = || {
        ApiError::new(
            &errors::INVALID_NUMBER,
            "Expected an integer as a decimal string that fits in int256.",
        )
        .with_field(field)
    };
    let (neg, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let mag = u256(field, digits).map_err(|_| bad())?;
    let v = I256::checked_from_sign_and_abs(
        if neg {
            alloy_primitives::Sign::Negative
        } else {
            alloy_primitives::Sign::Positive
        },
        mag,
    )
    .ok_or_else(bad)?;
    Ok(v)
}

/// Integer that must fit in `u64`.
pub fn u64_of(field: &str, s: &str) -> ApiResult<u64> {
    let v = u256(field, s)?;
    u64::try_from(v).map_err(|_| {
        ApiError::new(&errors::INVALID_NUMBER, "Value does not fit in 64 bits.").with_field(field)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_numbers() {
        assert_eq!(hex_bytes("x", "0x").unwrap(), Vec::<u8>::new());
        assert_eq!(hex_bytes("x", "0x0a").unwrap(), vec![10]);
        assert_eq!(hex_bytes("x", "0a").unwrap_err().code(), "evm.invalid_hex");
        assert_eq!(
            hex_bytes("x", "0xabc").unwrap_err().code(),
            "evm.invalid_hex"
        );
        assert_eq!(u256("n", "0x10").unwrap(), U256::from(16));
        assert_eq!(u256("n", "1000").unwrap(), U256::from(1000));
        assert!(u256("n", "1.5").is_err());
        assert!(u256("n", "-1").is_err());
        assert!(u256("n", &"9".repeat(79)).is_err());
        assert_eq!(i256("n", "-5").unwrap(), I256::try_from(-5).unwrap());
    }

    #[test]
    fn addresses_and_secrets() {
        let a = address("to", "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed").unwrap();
        assert_eq!(
            a.to_checksum(None),
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"
        );
        assert!(address("to", "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed").is_ok());
        assert_eq!(
            address("to", "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD")
                .unwrap_err()
                .code(),
            "evm.invalid_address"
        );
        let key = format!("0x{}", "ab".repeat(32));
        let e = address("to", &key).unwrap_err();
        assert_eq!(e.code(), "evm.forbidden_secret");
        assert_eq!(e.status(), 403);
        let phrase = "river stone cloud paper lamp forest window candle orbit maple quiet tiger";
        let e = reject_mnemonics(&serde_json::json!({ "message": phrase }), "").unwrap_err();
        assert_eq!(e.field.as_deref(), Some("message"));
        assert!(reject_mnemonics(&serde_json::json!({ "message": "Hello world" }), "").is_ok());
    }
}
