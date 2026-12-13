//! `evm.sig.verify`: who signed this? EIP-191 messages, EIP-712 typed data or a
//! raw digest. Externally owned accounts are checked by ecrecover (pure).
//! With `network` and `address`, a signature that does not recover to the
//! address is checked against the wallet contract with EIP-1271 through
//! `Ctx::rpc`.

use crate::{abi, errors, util};
use alloy_dyn_abi::eip712::TypedData;
use alloy_primitives::{Address, B256, Signature, eip191_hash_message};
use fnchain_contracts::evm;
use fnchain_shared_core::{ApiError, ApiResult, networks};
use fnchain_shared_engine::{Api, Ctx};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What was signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// EIP-191 `personal_sign`: the text is prefixed with "\x19Ethereum Signed Message:\n<length>".
    PersonalMessage,
    /// EIP-712 `eth_signTypedData_v4`.
    TypedData,
    /// A 32-byte digest that was signed as is.
    Hash,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyInput {
    pub kind: Kind,
    /// For `personal_message`: the text that was signed, or 0x hex bytes when `message_is_hex` is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Read `message` as 0x hex bytes instead of UTF-8 text.
    #[serde(default)]
    pub message_is_hex: bool,
    /// For `typed_data`: the object you passed to eth_signTypedData_v4 (`types`, `primaryType`, `domain`, `message`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed_data: Option<Value>,
    /// For `hash`: the 32-byte digest, 0x hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// 65 bytes (r, s, v with v 0, 1, 27 or 28) or 64 bytes (EIP-2098), 0x hex. Contract wallets may use any length when `network` is set.
    pub signature: String,
    /// The expected signer. Without it the API only reports who signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// A network such as `evm:1`. When set and `address` is a contract wallet, the signature is checked with EIP-1271 `isValidSignature`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct VerifyOutput {
    /// With `address`: whether the signature belongs to it. Without: whether a signer could be recovered.
    pub valid: bool,
    /// Account the signature recovers to (EIP-55). Absent for a contract-wallet signature that does not recover.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signer: Option<String>,
    /// The 32-byte digest that was signed.
    pub hash: String,
    /// `ecrecover` or `eip1271`.
    pub scheme: String,
    pub summary: String,
}

/// Most struct types in typed data, and fields in one struct.
const MAX_TYPED_STRUCTS: usize = 64;
const MAX_TYPED_FIELDS: usize = 64;

/// Bound what the EIP-712 resolver recurses over before it sees the data: a
/// chain of a thousand struct types, or an array type with tens of thousands of
/// `[]`, overflows a Worker's stack.
fn check_typed_data(v: &Value) -> ApiResult<()> {
    let too =
        |msg: String| ApiError::new(&errors::TYPE_TOO_COMPLEX, msg).with_field("typed_data.types");
    let Some(types) = v.get("types").and_then(Value::as_object) else {
        return Ok(());
    };
    if types.len() > MAX_TYPED_STRUCTS {
        return Err(too(format!("At most {MAX_TYPED_STRUCTS} struct types.")));
    }
    for fields in types.values() {
        let Some(fields) = fields.as_array() else {
            continue;
        };
        if fields.len() > MAX_TYPED_FIELDS {
            return Err(too(format!(
                "At most {MAX_TYPED_FIELDS} fields in one struct type."
            )));
        }
        for f in fields {
            if let Some(t) = f.get("type").and_then(Value::as_str) {
                abi::check_type_text("typed_data.types", t)?;
                if t.matches('[').count() > abi::MAX_TYPE_DEPTH {
                    return Err(too(format!(
                        "Arrays nest at most {} levels.",
                        abi::MAX_TYPE_DEPTH
                    )));
                }
            }
        }
    }
    Ok(())
}

/// ERC-1271: a valid signature returns the `isValidSignature` selector.
const IS_VALID_SIGNATURE: &str = "isValidSignature(bytes32,bytes)";

fn digest(input: &VerifyInput) -> ApiResult<B256> {
    match input.kind {
        Kind::PersonalMessage => {
            let m = input.message.as_deref().ok_or_else(|| {
                ApiError::invalid("message", "`personal_message` needs `message`.")
            })?;
            util::reject_mnemonics(&Value::String(m.to_string()), "message")?;
            if input.message_is_hex {
                Ok(eip191_hash_message(util::hex_bytes("message", m)?))
            } else {
                Ok(eip191_hash_message(m.as_bytes()))
            }
        }
        Kind::TypedData => {
            let v = input.typed_data.clone().ok_or_else(|| {
                ApiError::invalid("typed_data", "`typed_data` needs `typed_data`.")
            })?;
            check_typed_data(&v)?;
            let td: TypedData = serde_json::from_value(v).map_err(|e| {
                ApiError::new(
                    &errors::INVALID_TYPED_DATA,
                    format!("Cannot read typed data: {e}"),
                )
                .with_field("typed_data")
            })?;
            td.eip712_signing_hash().map_err(|e| {
                ApiError::new(
                    &errors::INVALID_TYPED_DATA,
                    format!("Cannot hash typed data: {e}"),
                )
                .with_field("typed_data")
            })
        }
        Kind::Hash => {
            let h = input
                .hash
                .as_deref()
                .ok_or_else(|| ApiError::invalid("hash", "`hash` kind needs `hash`."))?;
            util::b256("hash", h)
        }
    }
}

fn recover(sig: &[u8], hash: &B256) -> Option<Address> {
    let s = match sig.len() {
        65 => Signature::from_raw(sig).ok()?,
        64 => Signature::from_erc2098(sig),
        _ => return None,
    };
    s.recover_address_from_prehash(hash).ok()
}

async fn is_valid_1271(
    ctx: &Ctx,
    network: &str,
    wallet: &Address,
    hash: &B256,
    sig: &[u8],
) -> ApiResult<bool> {
    let f = abi::contract_function(&evm::ERC1271, IS_VALID_SIGNATURE)?;
    let data = abi::encode_call(
        &f,
        &[json!(util::hex0x(hash.as_slice())), json!(util::hex0x(sig))],
        "args",
    )?;
    let params = json!([{ "to": abi::checksum(wallet), "data": util::hex0x(&data) }, "latest"]);
    // A wallet that reverts says "not valid"; a node that is down is an error.
    let hex = match ctx.rpc(network, "eth_call", params).await {
        Ok(Value::String(h)) => h,
        Ok(_) => return Ok(false),
        Err(e) if e.message.to_ascii_lowercase().contains("revert") => return Ok(false),
        Err(e) => return Err(e),
    };
    let bytes = util::hex_bytes("result", &hex).unwrap_or_default();
    Ok(bytes.len() >= 4 && bytes[..4] == f.selector().0)
}

pub async fn verify(input: VerifyInput, ctx: Ctx) -> ApiResult<VerifyOutput> {
    if let Some(n) = input.network.as_deref()
        && !networks::is_allowed(n)
    {
        return Err(ApiError::invalid(
            "network",
            "Unsupported network. Send one of the supported networks, for example `evm:1`.",
        ));
    }
    util::reject_key_like("signature", &input.signature, &[])?;
    let sig = util::hex_bytes("signature", &input.signature)?;
    let hash = digest(&input)?;
    let expected = input
        .address
        .as_deref()
        .map(|a| util::address("address", a))
        .transpose()?;
    let recovered = recover(&sig, &hash);
    let hash_hex = util::hex0x(hash.as_slice());
    let done = |valid: bool, signer: Option<Address>, scheme: &str, summary: String| VerifyOutput {
        valid,
        signer: signer.map(|a| abi::checksum(&a)),
        hash: hash_hex.clone(),
        scheme: scheme.into(),
        summary,
    };
    match (expected, recovered) {
        (Some(a), Some(r)) if a == r => Ok(done(
            true,
            Some(r),
            "ecrecover",
            format!("Signed by {}.", abi::checksum(&a)),
        )),
        (Some(a), r) if input.network.is_some() => {
            let net = input.network.as_deref().unwrap_or_default();
            let ok = is_valid_1271(&ctx, net, &a, &hash, &sig).await?;
            let text = if ok {
                format!("{} accepted the signature (EIP-1271).", abi::checksum(&a))
            } else {
                format!("{} did not accept the signature (EIP-1271).", abi::checksum(&a))
            };
            Ok(done(ok, r, "eip1271", text))
        }
        (Some(a), Some(r)) => Ok(done(
            false,
            Some(r),
            "ecrecover",
            format!(
                "Signature recovers to {}, not {}.",
                abi::checksum(&r),
                abi::checksum(&a)
            ),
        )),
        (None, Some(r)) => Ok(done(
            true,
            Some(r),
            "ecrecover",
            format!("Signed by {}.", abi::checksum(&r)),
        )),
        (_, None) => Err(ApiError::new(
            &errors::INVALID_SIGNATURE,
            "Signature must be 65 bytes (r, s, v) or 64 bytes (EIP-2098), and recover a public key.",
        )
        .with_field("signature")),
    }
}

/// `evm.sig.verify` 1.0.0.
pub fn verify_v1() -> Api {
    Api::builder::<VerifyInput, VerifyOutput>("evm.sig.verify", "1.0.0")
        .summary("Verify an EVM signature")
        .description("Recovers the signer of an EIP-191 message, EIP-712 typed data or raw digest, and checks it against an expected address. Contract wallets are checked with EIP-1271 when you send `network`. Also returns the signed digest, so you can run isValidSignature yourself.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_SIGNATURE,
            &errors::INVALID_TYPED_DATA,
            &errors::TYPE_TOO_COMPLEX,
            &errors::FORBIDDEN_SECRET,
            &errors::ABI_ARGS_MISMATCH,
        ])
        .vectors(include_str!("../../vectors/evm.sig.verify.v1.json"))
        .handler_async(verify)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(input: Value) -> ApiResult<Value> {
        let e = crate::engine();
        futures::executor::block_on(async {
            e.dispatch("evm.sig.verify", 1, input, Ctx::pure())
                .await
                .map(|(v, _)| v)
        })
    }

    fn base(network: Value) -> Value {
        json!({
            "kind": "hash",
            "message": format!("0x{}", "11".repeat(32)),
            "signature": format!("0x{}", "22".repeat(65)),
            "address": "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266",
            "network": network,
        })
    }

    /// L8: a network name is checked against the list before it can name a secret.
    #[test]
    fn unlisted_networks_are_refused_before_any_node_call() {
        for bad in [
            "EVM:1",
            "evm-1",
            "evm:1 ",
            "internal_secret",
            "evm:999999",
            "../x",
        ] {
            let e = run(base(json!(bad))).unwrap_err();
            assert_eq!(e.code(), "invalid_input", "{bad:?}");
            assert_eq!(e.field.as_deref(), Some("network"), "{bad:?}");
        }
    }

    #[test]
    fn a_listed_network_reaches_the_node_port() {
        // `Ctx::pure()` has no node, so a listed network gets as far as the RPC
        // and fails there, not at validation.
        let e = run(base(json!("evm:1"))).unwrap_err();
        assert_ne!(e.field.as_deref(), Some("network"));
    }
}
