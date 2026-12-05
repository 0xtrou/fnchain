//! `evm.storage.slot`: where a Solidity variable lives. Start from a base slot
//! and walk a path of mapping keys, array indexes and struct members.

use crate::{abi, errors, util};
use alloy_dyn_abi::{DynSolType, DynSolValue};
use alloy_primitives::{U256, keccak256};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;

/// Most steps in one path.
pub const MAX_STEPS: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// `mapping(K => V)`: slot = keccak256(key . slot). Value types are padded to 32 bytes; `string` and `bytes` keys are hashed as is.
    Mapping {
        /// Solidity key type, for example `address`, `uint256`, `bytes32` or `string`.
        key_type: String,
        /// The key: integers as strings, addresses and bytes as 0x hex.
        key: Value,
    },
    /// Dynamic array `T[]`: slot = keccak256(slot) + index * element_slots.
    DynamicArray {
        /// Element index.
        index: String,
        /// 32-byte slots one element takes. Default 1.
        #[serde(default = "one")]
        element_slots: u64,
    },
    /// Fixed array `T[n]`: slot + index * element_slots.
    FixedArray {
        index: String,
        #[serde(default = "one")]
        element_slots: u64,
    },
    /// Struct member that starts `offset` slots after the struct.
    Struct {
        /// Slots between the struct's first slot and the member's first slot.
        offset: String,
    },
}

fn one() -> u64 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SlotInput {
    /// Slot of the variable as declared, a decimal string or 0x hex.
    pub base_slot: String,
    /// Steps from the variable to the value you want. Empty returns the base slot.
    #[serde(default)]
    pub path: Vec<Step>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SlotStep {
    pub op: String,
    /// Slot after this step, 32 bytes of 0x hex.
    pub slot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SlotOutput {
    /// The final slot, 32 bytes of 0x hex: use it with eth_getStorageAt.
    pub slot: String,
    /// Slot after each step.
    pub steps: Vec<SlotStep>,
}

fn word(n: U256) -> [u8; 32] {
    n.to_be_bytes::<32>()
}

fn overflow(field: &str) -> ApiError {
    ApiError::new(
        &errors::INVALID_NUMBER,
        "Slot arithmetic overflows 256 bits.",
    )
    .with_field(field)
}

fn key_bytes(ty: &str, key: &Value, field: &str) -> ApiResult<Vec<u8>> {
    let t: DynSolType = ty.parse().map_err(|e| {
        ApiError::new(&errors::INVALID_ABI, format!("Bad key type `{ty}`: {e}")).with_field(field)
    })?;
    match t {
        DynSolType::String => match key {
            Value::String(s) => Ok(s.as_bytes().to_vec()),
            _ => Err(
                ApiError::new(&errors::ABI_ARGS_MISMATCH, "Expected a string.").with_field(field),
            ),
        },
        DynSolType::Bytes => match key {
            Value::String(s) => util::hex_bytes(field, s),
            _ => {
                Err(ApiError::new(&errors::ABI_ARGS_MISMATCH, "Expected 0x hex.").with_field(field))
            }
        },
        DynSolType::Array(_) | DynSolType::FixedArray(..) | DynSolType::Tuple(_) => {
            Err(ApiError::new(
                &errors::INVALID_ABI,
                "Mapping keys must be value types, string or bytes.",
            )
            .with_field(field))
        }
        t => {
            let v: DynSolValue = abi::json_to_sol(&t, key, field)?;
            Ok(v.abi_encode())
        }
    }
}

pub fn slot(input: SlotInput) -> ApiResult<SlotOutput> {
    if input.path.len() > MAX_STEPS {
        return Err(ApiError::invalid(
            "path",
            format!("A path has at most {MAX_STEPS} steps."),
        ));
    }
    let mut cur = util::u256("base_slot", &input.base_slot)?;
    let mut steps = Vec::with_capacity(input.path.len());
    for (i, step) in input.path.iter().enumerate() {
        let f = format!("path[{i}]");
        let (op, next) = match step {
            Step::Mapping { key_type, key } => {
                let mut buf = key_bytes(key_type, key, &format!("{f}.key"))?;
                buf.extend_from_slice(&word(cur));
                ("mapping", U256::from_be_bytes(keccak256(&buf).0))
            }
            Step::DynamicArray {
                index,
                element_slots,
            } => {
                let idx = util::u256(&format!("{f}.index"), index)?;
                let start = U256::from_be_bytes(keccak256(word(cur)).0);
                let off = idx
                    .checked_mul(U256::from(*element_slots))
                    .ok_or_else(|| overflow(&f))?;
                (
                    "dynamic_array",
                    start.checked_add(off).ok_or_else(|| overflow(&f))?,
                )
            }
            Step::FixedArray {
                index,
                element_slots,
            } => {
                let idx = util::u256(&format!("{f}.index"), index)?;
                let off = idx
                    .checked_mul(U256::from(*element_slots))
                    .ok_or_else(|| overflow(&f))?;
                (
                    "fixed_array",
                    cur.checked_add(off).ok_or_else(|| overflow(&f))?,
                )
            }
            Step::Struct { offset } => {
                let off = util::u256(&format!("{f}.offset"), offset)?;
                ("struct", cur.checked_add(off).ok_or_else(|| overflow(&f))?)
            }
        };
        cur = next;
        steps.push(SlotStep {
            op: op.into(),
            slot: util::hex0x(&word(cur)),
        });
    }
    Ok(SlotOutput {
        slot: util::hex0x(&word(cur)),
        steps,
    })
}

/// `evm.storage.slot` 1.0.0.
pub fn slot_v1() -> Api {
    Api::builder::<SlotInput, SlotOutput>("evm.storage.slot", "1.0.0")
        .summary("Compute a Solidity storage slot")
        .description("Walks a path from a variable's declared slot through mapping keys, dynamic and fixed array indexes and struct members, and returns the slot for eth_getStorageAt. Follows the Solidity storage layout: mappings hash key and slot, dynamic arrays start at keccak256(slot).")
        .errors(&[
            &errors::INVALID_NUMBER,
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_ABI,
            &errors::ABI_ARGS_MISMATCH,
            &errors::FORBIDDEN_SECRET,
        ])
        .vectors(include_str!("../../vectors/evm.storage.slot.v1.json"))
        .handler(slot)
}
