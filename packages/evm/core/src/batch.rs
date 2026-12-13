//! `evm.tx.batch`: several calls in one transaction. Multicall3 `aggregate3`
//! (or `aggregate3Value` when a call sends ether) and the Safe `multiSend`
//! packed format. The result is unsigned calldata; nothing is signed or sent.

use crate::{abi, errors, util};
use alloy_primitives::{Address, U256};
use fnchain_contracts::evm;
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::Api;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Multicall3 is deployed at this address on every major EVM chain (packages/contracts/evm/multicall3).
pub const MULTICALL3: Address = match evm::MULTICALL3.everywhere {
    Some(a) => a,
    None => panic!("multicall3/meta.json needs a \"*\" address"),
};
/// Most calls in one batch.
pub const MAX_CALLS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// Multicall3 `aggregate3` (or `aggregate3Value` when any call has a value).
    Multicall3,
    /// Safe `multiSend(bytes)` with the packed transaction list, all `CALL` operations.
    SafeMultisend,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BatchCall {
    /// Target contract.
    pub to: String,
    /// Calldata, 0x hex. Default `0x`.
    #[serde(default)]
    pub data: Option<String>,
    /// Ether to send with the call, in wei. Default 0.
    #[serde(default)]
    pub value: Option<String>,
    /// Multicall3 only: let the batch continue when this call reverts. Default false.
    #[serde(default)]
    pub allow_failure: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BatchInput {
    pub format: Format,
    pub calls: Vec<BatchCall>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BatchOutput {
    /// Contract to call. Present for Multicall3; a Safe sends `multiSend` to its MultiSend contract by delegatecall.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Calldata for the batch, 0x hex.
    pub calldata: String,
    /// Selector of the batch function.
    pub selector: String,
    /// Total ether the batch needs, in wei.
    pub value: String,
    pub call_count: usize,
    pub summary: String,
}

struct Parsed {
    to: Address,
    data: Vec<u8>,
    value: U256,
    allow_failure: bool,
}

fn parse(calls: &[BatchCall]) -> ApiResult<Vec<Parsed>> {
    if calls.is_empty() || calls.len() > MAX_CALLS {
        return Err(ApiError::invalid(
            "calls",
            format!("Send between 1 and {MAX_CALLS} calls."),
        ));
    }
    calls
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let f = format!("calls[{i}]");
            Ok(Parsed {
                to: util::address(&format!("{f}.to"), &c.to)?,
                data: match &c.data {
                    Some(d) => util::hex_bytes(&format!("{f}.data"), d)?,
                    None => Vec::new(),
                },
                value: match &c.value {
                    Some(v) => util::u256(&format!("{f}.value"), v)?,
                    None => U256::ZERO,
                },
                allow_failure: c.allow_failure,
            })
        })
        .collect()
}

fn total(parsed: &[Parsed]) -> ApiResult<U256> {
    parsed.iter().try_fold(U256::ZERO, |acc, p| {
        acc.checked_add(p.value).ok_or_else(|| {
            ApiError::new(&errors::INVALID_NUMBER, "Total value overflows 256 bits.")
                .with_field("calls")
        })
    })
}

fn multicall3(parsed: &[Parsed], sum: U256) -> ApiResult<(Vec<u8>, String)> {
    let with_value = !sum.is_zero();
    let (sig, items): (&str, Vec<Value>) = if with_value {
        (
            "aggregate3Value((address,bool,uint256,bytes)[])",
            parsed
                .iter()
                .map(|p| {
                    json!([
                        abi::checksum(&p.to),
                        p.allow_failure,
                        p.value.to_string(),
                        util::hex0x(&p.data)
                    ])
                })
                .collect(),
        )
    } else {
        (
            "aggregate3((address,bool,bytes)[])",
            parsed
                .iter()
                .map(|p| json!([abi::checksum(&p.to), p.allow_failure, util::hex0x(&p.data)]))
                .collect(),
        )
    };
    let f = abi::contract_function(&evm::MULTICALL3, sig)?;
    let data = abi::encode_call(&f, &[Value::Array(items)], "calls")?;
    Ok((data, util::hex0x(f.selector().as_slice())))
}

fn safe_multisend(parsed: &[Parsed]) -> ApiResult<(Vec<u8>, String)> {
    let mut packed = Vec::new();
    for p in parsed {
        packed.push(0u8);
        packed.extend_from_slice(p.to.as_slice());
        packed.extend_from_slice(&p.value.to_be_bytes::<32>());
        packed.extend_from_slice(&U256::from(p.data.len()).to_be_bytes::<32>());
        packed.extend_from_slice(&p.data);
    }
    let f = abi::contract_function(&evm::SAFE_MULTISEND, "multiSend(bytes)")?;
    let data = abi::encode_call(&f, &[json!(util::hex0x(&packed))], "calls")?;
    Ok((data, util::hex0x(f.selector().as_slice())))
}

pub fn batch(input: BatchInput) -> ApiResult<BatchOutput> {
    let parsed = parse(&input.calls)?;
    let sum = total(&parsed)?;
    let (data, selector, to) = match input.format {
        Format::Multicall3 => {
            let (d, s) = multicall3(&parsed, sum)?;
            (d, s, Some(abi::checksum(&MULTICALL3)))
        }
        Format::SafeMultisend => {
            let (d, s) = safe_multisend(&parsed)?;
            (d, s, None)
        }
    };
    Ok(BatchOutput {
        to,
        summary: format!(
            "{} calls in one {} batch, {} wei in total.",
            parsed.len(),
            match input.format {
                Format::Multicall3 => "Multicall3",
                Format::SafeMultisend => "Safe MultiSend",
            },
            sum
        ),
        calldata: util::hex0x(&data),
        selector,
        value: sum.to_string(),
        call_count: parsed.len(),
    })
}

/// `evm.tx.batch` 1.0.0.
pub fn batch_v1() -> Api {
    Api::builder::<BatchInput, BatchOutput>("evm.tx.batch", "1.0.0")
        .summary("Batch calls into one transaction")
        .description("Packs up to 256 calls into Multicall3 aggregate3 (aggregate3Value when a call sends ether) or into Safe multiSend calldata. Returns unsigned calldata and the total value; the caller signs and sends it.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_NUMBER,
            &errors::FORBIDDEN_SECRET,
        ])
        .vectors(include_str!("../../vectors/evm.tx.batch.v1.json"))
        .handler(batch)
}
