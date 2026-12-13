//! `evm.tx.decode`: a signed raw transaction (legacy, EIP-2930, EIP-1559,
//! EIP-4844, EIP-7702) or bare calldata → fields, signer, hash and the
//! decoded call.

use crate::abi::{self, DecodedCall};
use crate::{errors, units, util};
use alloy_consensus::transaction::SignerRecoverable;
use alloy_consensus::{Transaction, TxEip4844Variant, TxEnvelope};
use alloy_eips::eip2718::{Decodable2718, Typed2718};
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::Api;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TxDecodeInput {
    /// Signed raw transaction as 0x hex, as returned by eth_getRawTransactionByHash or a signer. Send this or `calldata`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx: Option<String>,
    /// Bare calldata (0x hex) to decode without a transaction around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calldata: Option<String>,
    /// JSON ABI of the called contract (array, one fragment, or an artifact with `abi`). Without it, only ERC-20 transfer, approve and transferFrom are recognized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abi: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AccessListEntry {
    pub address: String,
    pub storage_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AuthorizationEntry {
    /// Chain id the authorization is valid on; `0` means any chain.
    pub chain_id: String,
    /// Contract the authority delegates its code to.
    pub address: String,
    pub nonce: String,
    pub y_parity: u8,
    pub r: String,
    pub s: String,
    /// Account that signed the authorization, recovered from its signature. Absent when it does not recover (such an entry is skipped on chain).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TxSignature {
    pub r: String,
    pub s: String,
    pub y_parity: u8,
    /// `v` as it appears on the wire: 27/28 or EIP-155 (`chain_id * 2 + 35 + y_parity`) for legacy, the y parity for typed transactions.
    pub v: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DecodedTx {
    /// `legacy`, `eip2930`, `eip1559`, `eip4844` or `eip7702`.
    #[serde(rename = "type")]
    pub kind: String,
    /// EIP-2718 type byte: 0 for legacy.
    pub type_id: u8,
    /// Transaction hash.
    pub hash: String,
    /// Sender recovered from the signature (EIP-55).
    pub from: String,
    /// Recipient; absent for contract creation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub contract_creation: bool,
    /// Absent for legacy transactions signed without EIP-155 replay protection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chain_id: Option<String>,
    pub nonce: String,
    pub gas_limit: String,
    /// Legacy and EIP-2930 only, in wei.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_price: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fee_per_gas: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_priority_fee_per_gas: Option<String>,
    /// EIP-4844 only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fee_per_blob_gas: Option<String>,
    /// EIP-4844 only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blob_versioned_hashes: Option<Vec<String>>,
    /// EIP-4844 only: true when the input carried the blobs sidecar (network form).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_blob_sidecar: Option<bool>,
    /// Value in wei.
    pub value: String,
    /// Calldata, or init code for contract creation.
    pub data: String,
    /// Typed transactions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_list: Option<Vec<AccessListEntry>>,
    /// EIP-7702 only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authorization_list: Option<Vec<AuthorizationEntry>>,
    pub signature: TxSignature,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TxDecodeOutput {
    /// The transaction, when `tx` was sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transaction: Option<DecodedTx>,
    /// The decoded call. Absent for plain transfers and contract creation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<DecodedCall>,
    /// One line for agents.
    pub summary: String,
}

pub fn decode(input: TxDecodeInput) -> ApiResult<TxDecodeOutput> {
    let (funcs, matched_by) = match &input.abi {
        Some(a) => (abi::functions_from_abi("abi", a)?, "abi"),
        None => (abi::erc20_functions(), "erc20"),
    };
    let strict = input.abi.is_some();
    match (&input.tx, &input.calldata) {
        (Some(raw), None) => {
            let bytes = util::hex_bytes("tx", raw)?;
            let tx = decode_tx(&bytes)?;
            let call = if tx.contract_creation || tx.data == "0x" {
                None
            } else {
                let data = util::hex_bytes("tx", &tx.data)?;
                decode_data(&funcs, &data, matched_by, strict, "tx")?
            };
            let summary = tx_summary(&tx, call.as_ref());
            Ok(TxDecodeOutput {
                transaction: Some(tx),
                call,
                summary,
            })
        }
        (None, Some(cd)) => {
            let data = util::hex_bytes("calldata", cd)?;
            let call = decode_data(&funcs, &data, matched_by, strict, "calldata")?;
            let summary = match &call {
                Some(c) => format!("Calls {}.", abi::call_text(c)),
                None => {
                    "Empty calldata: a plain transfer or a call to the fallback function.".into()
                }
            };
            Ok(TxDecodeOutput {
                transaction: None,
                call,
                summary,
            })
        }
        _ => Err(ApiError::invalid(
            "tx",
            "Send exactly one of `tx` or `calldata`.",
        )),
    }
}

fn decode_data(
    funcs: &[alloy_json_abi::Function],
    data: &[u8],
    matched_by: &str,
    strict: bool,
    field: &str,
) -> ApiResult<Option<DecodedCall>> {
    if data.is_empty() {
        return Ok(None);
    }
    if data.len() < 4 {
        return Ok(Some(DecodedCall {
            selector: util::hex0x(data),
            function: None,
            signature: None,
            args: Vec::new(),
            matched_by: None,
        }));
    }
    match abi::decode_call(funcs, data, matched_by, field) {
        Ok(c) => Ok(Some(c)),
        Err(e) if strict => Err(e),
        Err(_) => Ok(Some(DecodedCall {
            selector: util::hex0x(&data[..4]),
            function: None,
            signature: None,
            args: Vec::new(),
            matched_by: None,
        })),
    }
}

fn type_name(ty: u8) -> &'static str {
    match ty {
        0 => "legacy",
        1 => "eip2930",
        2 => "eip1559",
        3 => "eip4844",
        _ => "eip7702",
    }
}

/// Most EIP-7702 authorizations decoded in one call (one ecrecover each).
pub const MAX_AUTHORIZATIONS: usize = 32;

fn tx_err(msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::TX_DECODE_FAILED, msg).with_field("tx")
}

/// Decode and recover a signed transaction. The bytes must hold exactly one
/// transaction.
pub fn decode_tx(bytes: &[u8]) -> ApiResult<DecodedTx> {
    if bytes.is_empty() {
        return Err(tx_err("Transaction is empty."));
    }
    if bytes[0] < 0x7f && bytes[0] > 4 {
        return Err(tx_err(format!(
            "Transaction type 0x{:02x} is not supported. Supported: legacy, 0x01, 0x02, 0x03, 0x04.",
            bytes[0]
        )));
    }
    let mut buf = bytes;
    let env =
        TxEnvelope::decode_2718(&mut buf).map_err(|e| tx_err(format!("Cannot decode: {e}")))?;
    if !buf.is_empty() {
        return Err(tx_err(format!(
            "{} bytes left after the transaction.",
            buf.len()
        )));
    }
    // Each authorization costs one signature recovery; the body limit alone would allow thousands.
    if env
        .authorization_list()
        .is_some_and(|l| l.len() > MAX_AUTHORIZATIONS)
    {
        return Err(ApiError::new(
            &errors::TOO_MANY_AUTHORIZATIONS,
            format!("At most {MAX_AUTHORIZATIONS} authorizations per transaction."),
        )
        .with_field("tx"));
    }
    let from = env.recover_signer().map_err(|_| {
        ApiError::new(
            &errors::INVALID_SIGNATURE,
            "No sender can be recovered from the signature (bad r, s or a high s value, EIP-2).",
        )
        .with_field("tx")
    })?;
    let ty = env.ty();
    let sig = env.signature();
    let parity = u8::from(sig.v());
    let v = if ty == 0 {
        match env.chain_id() {
            Some(c) => (u128::from(parity) + 35 + 2 * u128::from(c)).to_string(),
            None => (27 + parity).to_string(),
        }
    } else {
        parity.to_string()
    };
    let has_sidecar = match &env {
        TxEnvelope::Eip4844(s) => Some(matches!(s.tx(), TxEip4844Variant::TxEip4844WithSidecar(_))),
        _ => None,
    };
    let to = env.to();
    Ok(DecodedTx {
        kind: type_name(ty).into(),
        type_id: ty,
        hash: env.tx_hash().to_string(),
        from: abi::checksum(&from),
        to: to.map(|a| abi::checksum(&a)),
        contract_creation: to.is_none(),
        chain_id: env.chain_id().map(|c| c.to_string()),
        nonce: env.nonce().to_string(),
        gas_limit: env.gas_limit().to_string(),
        gas_price: if ty <= 1 {
            env.gas_price().map(|g| g.to_string())
        } else {
            None
        },
        max_fee_per_gas: (ty >= 2).then(|| env.max_fee_per_gas().to_string()),
        max_priority_fee_per_gas: if ty >= 2 {
            env.max_priority_fee_per_gas().map(|g| g.to_string())
        } else {
            None
        },
        max_fee_per_blob_gas: env.max_fee_per_blob_gas().map(|g| g.to_string()),
        blob_versioned_hashes: env
            .blob_versioned_hashes()
            .map(|h| h.iter().map(|x| x.to_string()).collect()),
        has_blob_sidecar: has_sidecar,
        value: env.value().to_string(),
        data: util::hex0x(env.input()),
        access_list: env.access_list().map(|l| {
            l.iter()
                .map(|i| AccessListEntry {
                    address: abi::checksum(&i.address),
                    storage_keys: i.storage_keys.iter().map(|k| k.to_string()).collect(),
                })
                .collect()
        }),
        authorization_list: env.authorization_list().map(|l| {
            l.iter()
                .map(|a| AuthorizationEntry {
                    chain_id: a.chain_id().to_string(),
                    address: abi::checksum(a.address()),
                    nonce: a.nonce().to_string(),
                    y_parity: a.y_parity(),
                    r: format!("{:#066x}", a.r()),
                    s: format!("{:#066x}", a.s()),
                    authority: a.recover_authority().ok().map(|x| abi::checksum(&x)),
                })
                .collect()
        }),
        signature: TxSignature {
            r: format!("{:#066x}", sig.r()),
            s: format!("{:#066x}", sig.s()),
            y_parity: parity,
            v,
        },
    })
}

fn tx_summary(tx: &DecodedTx, call: Option<&DecodedCall>) -> String {
    let kind = match tx.type_id {
        0 => "Legacy",
        1 => "EIP-2930",
        2 => "EIP-1559",
        3 => "EIP-4844 blob",
        _ => "EIP-7702",
    };
    let chain = tx.chain_id.as_deref().map_or_else(
        || " without replay protection".to_string(),
        |c| format!(" on chain {c}"),
    );
    let mut s = format!("{kind} transaction{chain} from {}", tx.from);
    match &tx.to {
        Some(to) => s.push_str(&format!(" to {to}")),
        None => s.push_str(", creating a contract"),
    }
    if tx.value != "0" {
        s.push_str(&format!(
            ", value {} wei ({} in 18-decimal units)",
            tx.value,
            units::format_units_str(&tx.value, 18)
        ));
    }
    if let Some(c) = call {
        s.push_str(&format!(", calls {}", abi::call_text(c)));
    }
    if let Some(list) = &tx.authorization_list {
        s.push_str(&format!(", with {} authorization(s)", list.len()));
    }
    if let Some(h) = &tx.blob_versioned_hashes {
        s.push_str(&format!(", carrying {} blob(s)", h.len()));
    }
    s.push('.');
    s
}

/// `evm.tx.decode` 1.0.0.
pub fn decode_v1() -> Api {
    Api::builder::<TxDecodeInput, TxDecodeOutput>("evm.tx.decode", "1.0.0")
        .summary("Decode a raw transaction or calldata")
        .description("Turns a signed raw transaction (legacy, EIP-2930, EIP-1559, EIP-4844, EIP-7702) into JSON: hash, recovered sender, fees, access list and the decoded call. Send a JSON ABI to decode calls to any contract; without one, ERC-20 transfer, approve and transferFrom are recognized. Bare calldata is decoded the same way.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::TX_DECODE_FAILED,
            &errors::TOO_MANY_AUTHORIZATIONS,
            &errors::INVALID_SIGNATURE,
            &errors::INVALID_ABI,
            &errors::TYPE_TOO_COMPLEX,
            &errors::CALLDATA_DECODE_FAILED,
        ])
        .vectors(include_str!("../../vectors/evm.tx.decode.v1.json"))
        .handler(decode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::keccak256;

    #[test]
    fn eip155_example_from_the_eip() {
        let raw = "0xf86c098504a817c800825208943535353535353535353535353535353535353535880de0b6b3a76400008025a028ef61340bd939bc2195fe537567866003e1a15d3c71ff63e1590620aa636276a067cbe9d8997f761aecb703304b3800ccf555c9f3dc64214b297fb1966a3b6d83";
        let bytes = util::hex_bytes("tx", raw).unwrap();
        let tx = decode_tx(&bytes).unwrap();
        assert_eq!(tx.from, "0x9d8A62f656a8d1615C1294fd71e9CFb3E4855A4F");
        assert_eq!(tx.signature.v, "37");
        assert_eq!(tx.hash, keccak256(&bytes).to_string());
    }

    #[test]
    fn rejects_trailing_bytes_and_unknown_types() {
        let raw = "0xf86c098504a817c800825208943535353535353535353535353535353535353535880de0b6b3a76400008025a028ef61340bd939bc2195fe537567866003e1a15d3c71ff63e1590620aa636276a067cbe9d8997f761aecb703304b3800ccf555c9f3dc64214b297fb1966a3b6d8300";
        let bytes = util::hex_bytes("tx", raw).unwrap();
        assert_eq!(
            decode_tx(&bytes).unwrap_err().code(),
            "evm.tx_decode_failed"
        );
        assert_eq!(
            decode_tx(&[0x05, 0xc0]).unwrap_err().code(),
            "evm.tx_decode_failed"
        );
        assert_eq!(decode_tx(&[]).unwrap_err().code(), "evm.tx_decode_failed");
    }
}
