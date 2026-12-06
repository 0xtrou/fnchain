//! `evm.codec.rlp-ssz`: RLP encode and decode of nested lists and byte
//! strings. The format is an input field because the Worker gets only the API
//! id and the body; SSZ is not live and returns `api_not_available`.

use crate::{errors, util};
use alloy_primitives::U256;
use alloy_rlp::Header;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use snapfzz_shared_core::{ApiError, ApiResult, codes};
use snapfzz_shared_engine::Api;

/// Deepest list nesting accepted, in both directions.
pub const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Encode,
    Decode,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CodecInput {
    /// `rlp` (POST /v1/evm/codec/rlp) or `ssz` (POST /v1/evm/codec/ssz). Required: send the format that matches the route. Only `rlp` is live.
    pub format: String,
    /// `encode` (value → bytes) or `decode` (bytes → value).
    pub action: Action,
    /// For `encode`: a JSON array is a list; a 0x hex string is a byte string; a decimal string or JSON integer is an unsigned integer (minimal big-endian, zero is the empty string).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// For `decode`: one RLP item as 0x hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CodecOutput {
    pub format: String,
    /// Encoded bytes (encode).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Decoded value (decode): lists as arrays, byte strings as 0x hex.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    pub summary: String,
}

pub fn run(input: CodecInput) -> ApiResult<CodecOutput> {
    match input.format.as_str() {
        "rlp" => {}
        "ssz" => {
            return Err(ApiError::new(
                &codes::API_NOT_AVAILABLE,
                "SSZ is not live yet. RLP is: send \"format\": \"rlp\".",
            )
            .with_field("format"));
        }
        _ => {
            return Err(ApiError::invalid(
                "format",
                "Format must be \"rlp\" or \"ssz\".",
            ));
        }
    }
    match input.action {
        Action::Encode => {
            let v = input
                .value
                .ok_or_else(|| ApiError::invalid("value", "Encode needs `value`."))?;
            let mut out = Vec::new();
            encode_value(&v, "value", 0, &mut out)?;
            Ok(CodecOutput {
                format: "rlp".into(),
                summary: format!("RLP encoding, {} bytes.", out.len()),
                data: Some(util::hex0x(&out)),
                value: None,
            })
        }
        Action::Decode => {
            let d = input
                .data
                .ok_or_else(|| ApiError::invalid("data", "Decode needs `data`."))?;
            let bytes = util::hex_bytes("data", &d)?;
            let mut buf = bytes.as_slice();
            let v = decode_item(&mut buf, 0)?;
            if !buf.is_empty() {
                return Err(rlp_err(format!(
                    "{} bytes left after the first item.",
                    buf.len()
                )));
            }
            let summary = match &v {
                Value::Array(items) => format!("RLP list of {} items.", items.len()),
                _ => "RLP byte string.".into(),
            };
            Ok(CodecOutput {
                format: "rlp".into(),
                data: None,
                value: Some(v),
                summary,
            })
        }
    }
}

fn rlp_err(msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::RLP_DECODE_FAILED, msg).with_field("data")
}

fn value_err(field: &str, msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::INVALID_RLP_VALUE, msg).with_field(field)
}

fn put_header(list: bool, len: usize, out: &mut Vec<u8>) {
    Header {
        list,
        payload_length: len,
    }
    .encode(out);
}

fn put_bytes(b: &[u8], out: &mut Vec<u8>) {
    if b.len() == 1 && b[0] < 0x80 {
        out.push(b[0]);
    } else {
        put_header(false, b.len(), out);
        out.extend_from_slice(b);
    }
}

fn encode_value(v: &Value, field: &str, depth: usize, out: &mut Vec<u8>) -> ApiResult<()> {
    if depth > MAX_DEPTH {
        return Err(value_err(
            field,
            format!("Lists nest deeper than {MAX_DEPTH}."),
        ));
    }
    match v {
        Value::Array(items) => {
            let mut payload = Vec::new();
            for (i, x) in items.iter().enumerate() {
                encode_value(x, &format!("{field}[{i}]"), depth + 1, &mut payload)?;
            }
            put_header(true, payload.len(), out);
            out.extend_from_slice(&payload);
            Ok(())
        }
        Value::String(s) if s.starts_with("0x") || s.starts_with("0X") => {
            put_bytes(&util::hex_bytes(field, s)?, out);
            Ok(())
        }
        Value::String(s) => {
            let n = util::u256(field, s).map_err(|_| {
                value_err(
                    field,
                    "Strings must be 0x hex (bytes) or decimal digits (an integer).",
                )
            })?;
            put_bytes(&int_bytes(n), out);
            Ok(())
        }
        Value::Number(n) => {
            let n = n
                .as_u64()
                .ok_or_else(|| value_err(field, "Numbers must be non-negative integers."))?;
            put_bytes(&int_bytes(U256::from(n)), out);
            Ok(())
        }
        _ => Err(value_err(
            field,
            "Use arrays for lists and 0x hex or decimal strings for leaves.",
        )),
    }
}

fn int_bytes(n: U256) -> Vec<u8> {
    let be = n.to_be_bytes::<32>();
    let first = be.iter().position(|b| *b != 0).unwrap_or(32);
    be[first..].to_vec()
}

fn decode_item(buf: &mut &[u8], depth: usize) -> ApiResult<Value> {
    if depth > MAX_DEPTH {
        return Err(rlp_err(format!("Lists nest deeper than {MAX_DEPTH}.")));
    }
    let h = Header::decode(buf).map_err(|e| rlp_err(format!("Bad RLP: {e}")))?;
    if buf.len() < h.payload_length {
        return Err(rlp_err("Item is longer than the data."));
    }
    let (payload, rest) = buf.split_at(h.payload_length);
    *buf = rest;
    if !h.list {
        return Ok(Value::String(util::hex0x(payload)));
    }
    let mut items = Vec::new();
    let mut inner = payload;
    while !inner.is_empty() {
        items.push(decode_item(&mut inner, depth + 1)?);
    }
    Ok(Value::Array(items))
}

/// `evm.codec.rlp-ssz` 1.0.0. Only RLP is live; SSZ answers `api_not_available`.
pub fn rlp_v1() -> Api {
    Api::builder::<CodecInput, CodecOutput>("evm.codec.rlp-ssz", "1.0.0")
        .summary("RLP encode and decode")
        .description("Encodes nested JSON lists and byte strings to RLP and decodes canonical RLP back to JSON. Send `format: \"rlp\"`. Decoding rejects truncated data, non-canonical forms and bytes after the item. SSZ is not live yet.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::RLP_DECODE_FAILED,
            &errors::INVALID_RLP_VALUE,
            &errors::INVALID_NUMBER,
        ])
        .vectors(include_str!("../../vectors/evm.codec.rlp-ssz.v1.json"))
        .handler(run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn enc(v: Value) -> String {
        let mut out = Vec::new();
        encode_value(&v, "value", 0, &mut out).unwrap();
        util::hex0x(&out)
    }

    fn dec(h: &str) -> ApiResult<Value> {
        run(CodecInput {
            format: "rlp".into(),
            action: Action::Decode,
            value: None,
            data: Some(h.into()),
        })
        .map(|o| o.value.unwrap_or(Value::Null))
    }

    #[test]
    fn ethereum_wiki_examples() {
        assert_eq!(enc(json!("0x646f67")), "0x83646f67");
        assert_eq!(enc(json!(["0x636174", "0x646f67"])), "0xc88363617483646f67");
        assert_eq!(enc(json!("0x")), "0x80");
        assert_eq!(enc(json!([])), "0xc0");
        assert_eq!(enc(json!("0")), "0x80");
        assert_eq!(enc(json!(15)), "0x0f");
        assert_eq!(enc(json!("1024")), "0x820400");
        assert_eq!(enc(json!([[], [[]], [[], [[]]]])), "0xc7c0c1c0c3c0c1c0");
    }

    #[test]
    fn round_trip_and_canonical_checks() {
        let v = json!(["0x636174", ["0x01", "0x"], "0xff"]);
        let h = enc(v.clone());
        assert_eq!(dec(&h).unwrap(), v);
        assert_eq!(dec("0x8180").unwrap(), json!("0x80"));
        assert_eq!(dec("0x8100").unwrap_err().code(), "evm.rlp_decode_failed");
        assert_eq!(dec("0x8101").unwrap_err().code(), "evm.rlp_decode_failed");
        assert_eq!(dec("0x83646f").unwrap_err().code(), "evm.rlp_decode_failed");
        assert_eq!(dec("0x80ff").unwrap_err().code(), "evm.rlp_decode_failed");
        let deep = format!("0x{}", "c1".repeat(100) + "c0");
        assert_eq!(dec(&deep).unwrap_err().code(), "evm.rlp_decode_failed");
    }
}
