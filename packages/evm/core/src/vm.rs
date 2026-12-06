//! `evm.vm.execute`: the EVM as a function. Run bytecode against a state you
//! supply, in a pure interpreter (revm), and get back the output, gas used,
//! logs and every account and storage slot the call changed. Nothing is read
//! from a node and nothing is kept: the same input gives the same answer.

use crate::vm_run;
use crate::{errors, util};
use alloy_primitives::{Address, B256, Bytes, U256};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;
use std::collections::BTreeMap;

/// Largest gas limit of one call.
pub const MAX_GAS: u64 = 30_000_000;
/// Largest calldata or code, in bytes. Init code is capped by EIP-3860.
pub const MAX_CODE: usize = 49_152;
/// Largest calldata, in bytes.
pub const MAX_CALLDATA: usize = 128 * 1024;
/// Most accounts in `state`.
pub const MAX_ACCOUNTS: usize = 64;
/// Most storage slots across `state`.
pub const MAX_SLOTS: usize = 4096;
/// Most memory one call may allocate, in bytes.
pub const MAX_MEMORY: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Call the contract at `to`. Its code is `code`, or the code of `to` in `state`.
    #[default]
    Call,
    /// Deploy: run `code` as init code, with `calldata` appended as constructor arguments.
    Create,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Hardfork {
    London,
    Paris,
    Shanghai,
    Cancun,
    #[default]
    Prague,
    Osaka,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountInput {
    /// Balance in wei. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<String>,
    /// Nonce. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    /// Runtime code as 0x hex. Default none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Storage: slot to value, each an integer string or 0x hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BlockInput {
    /// Block number. Default 20000000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// Block timestamp in seconds. Default 1700000000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// Block gas limit. Default 30000000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gas_limit: Option<String>,
    /// Base fee in wei. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basefee: Option<String>,
    /// Block beneficiary address. Default the zero address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coinbase: Option<String>,
    /// PREVRANDAO as 32 bytes of 0x hex. Default zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prevrandao: Option<String>,
    /// Chain id. Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VmInput {
    /// `call` (default) or `create`.
    #[serde(default)]
    pub mode: Mode,
    /// Bytecode as 0x hex, up to 49,152 bytes. In `call` mode it is installed at `to`, replacing any code `state` has there. In `create` mode it is the init code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Calldata as 0x hex, up to 128 KiB. Default empty. In `create` mode it is appended to `code`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calldata: Option<String>,
    /// Caller. Default `0x0000000000000000000000000000000000001000`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Callee in `call` mode. Default `0x0000000000000000000000000000000000002000`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Wei sent with the call. The caller needs the balance. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Gas limit, at most 30,000,000. Default 30,000,000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gas_limit: Option<String>,
    /// Starting state: address to account. Up to 64 accounts and 4,096 storage slots. Anything not listed is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<BTreeMap<String, AccountInput>>,
    /// Block environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<BlockInput>,
    /// Rules to run under. Default `prague`.
    #[serde(default)]
    pub hardfork: Hardfork,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LogOutput {
    pub address: String,
    pub topics: Vec<String>,
    pub data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SlotChange {
    /// Slot, 32 bytes of 0x hex.
    pub slot: String,
    /// Value before the call, 32 bytes of 0x hex.
    pub before: String,
    /// Value after the call, 32 bytes of 0x hex.
    pub after: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AccountChange {
    pub address: String,
    /// Balance in wei before and after, when it changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance_before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance_after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce_before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce_after: Option<String>,
    /// Runtime code after the call, when it changed (a deployment).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_after: Option<String>,
    /// True when the account was created by this call.
    pub created: bool,
    /// True when the account was destroyed by SELFDESTRUCT in the same transaction that created it.
    pub selfdestructed: bool,
    /// Storage slots whose value changed, in slot order.
    pub storage: Vec<SlotChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct VmOutput {
    /// `success`, `revert` or `halt`.
    pub status: String,
    pub success: bool,
    /// Return data, or revert data, as 0x hex. In `create` mode on success it is the deployed runtime code.
    pub output: String,
    /// Gas used by the transaction, intrinsic gas included, after refunds.
    pub gas_used: String,
    /// Refund applied to `gas_used`.
    pub gas_refunded: String,
    /// Decoded `Error(string)` or `Panic(uint256)` message of a revert. Custom errors are left in `output`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revert_reason: Option<String>,
    /// Why execution halted, for example `OutOfGas`, `InvalidFEOpcode` or `StackUnderflow`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub halt_reason: Option<String>,
    /// Logs emitted, in order. Empty after a revert or halt.
    pub logs: Vec<LogOutput>,
    /// Address of the new contract in `create` mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_address: Option<String>,
    /// Accounts that changed, sorted by address. Empty after a revert or halt, apart from the caller's gas and nonce.
    pub state_changes: Vec<AccountChange>,
    pub summary: String,
}

/// Parsed, checked input.
pub struct Plan {
    pub mode: Mode,
    pub code: Option<Bytes>,
    pub calldata: Bytes,
    pub from: Address,
    pub to: Address,
    pub value: U256,
    pub gas_limit: u64,
    pub state: BTreeMap<Address, Account>,
    pub block: Block,
    pub hardfork: Hardfork,
}

pub struct Account {
    pub balance: U256,
    pub nonce: u64,
    pub code: Bytes,
    pub storage: BTreeMap<U256, U256>,
}

pub struct Block {
    pub number: U256,
    pub timestamp: U256,
    pub gas_limit: u64,
    pub basefee: u64,
    pub coinbase: Address,
    pub prevrandao: B256,
    pub chain_id: u64,
}

fn limit(msg: impl Into<String>, field: &str) -> ApiError {
    ApiError::new(&errors::VM_LIMIT_EXCEEDED, msg).with_field(field)
}

fn code_field(field: &str, s: &str, max: usize) -> ApiResult<Bytes> {
    let b = util::hex_bytes(field, s)?;
    if b.len() > max {
        return Err(limit(
            format!("At most {max} bytes ({} sent).", b.len()),
            field,
        ));
    }
    Ok(b.into())
}

fn opt_u256(field: &str, v: &Option<String>, default: U256) -> ApiResult<U256> {
    v.as_deref().map_or(Ok(default), |s| util::u256(field, s))
}

fn opt_u64(field: &str, v: &Option<String>, default: u64) -> ApiResult<u64> {
    v.as_deref().map_or(Ok(default), |s| util::u64_of(field, s))
}

fn account(addr: &str, a: &AccountInput, slots: &mut usize) -> ApiResult<Account> {
    let f = |k: &str| format!("state.{addr}.{k}");
    let mut storage = BTreeMap::new();
    for (k, v) in a.storage.iter().flatten() {
        *slots += 1;
        if *slots > MAX_SLOTS {
            return Err(limit(
                format!("State holds at most {MAX_SLOTS} storage slots."),
                "state",
            ));
        }
        let key = util::u256(&f("storage"), k)?;
        if storage.insert(key, util::u256(&f("storage"), v)?).is_some() {
            return Err(ApiError::invalid(f("storage"), "A slot is listed twice."));
        }
    }
    Ok(Account {
        balance: opt_u256(&f("balance"), &a.balance, U256::ZERO)?,
        nonce: opt_u64(&f("nonce"), &a.nonce, 0)?,
        code: a
            .code
            .as_deref()
            .map_or(Ok(Bytes::new()), |c| code_field(&f("code"), c, MAX_CODE))?,
        storage,
    })
}

fn plan(input: VmInput) -> ApiResult<Plan> {
    let code = input
        .code
        .as_deref()
        .map(|c| code_field("code", c, MAX_CODE))
        .transpose()?;
    if input.mode == Mode::Create && code.is_none() {
        return Err(ApiError::invalid(
            "code",
            "Create mode needs init code in `code`.",
        ));
    }
    let calldata: Bytes = input.calldata.as_deref().map_or(Ok(Bytes::new()), |c| {
        code_field("calldata", c, MAX_CALLDATA)
    })?;
    let addr = |field: &str, v: &Option<String>, default: &str| {
        util::address(field, v.as_deref().unwrap_or(default))
    };
    let from = addr(
        "from",
        &input.from,
        "0x0000000000000000000000000000000000001000",
    )?;
    let to = addr(
        "to",
        &input.to,
        "0x0000000000000000000000000000000000002000",
    )?;
    let gas_limit = opt_u64("gas_limit", &input.gas_limit, MAX_GAS)?;
    if gas_limit == 0 || gas_limit > MAX_GAS {
        return Err(limit(
            format!("Gas limit is between 1 and {MAX_GAS}."),
            "gas_limit",
        ));
    }
    let mut state = BTreeMap::new();
    let mut slots = 0usize;
    if let Some(s) = &input.state {
        if s.len() > MAX_ACCOUNTS {
            return Err(limit(
                format!("State holds at most {MAX_ACCOUNTS} accounts."),
                "state",
            ));
        }
        for (k, a) in s {
            let address = util::address(&format!("state.{k}"), k)?;
            if state.insert(address, account(k, a, &mut slots)?).is_some() {
                return Err(ApiError::invalid("state", "An address is listed twice."));
            }
        }
    }
    let b = input.block.clone().unwrap_or_default();
    let block = Block {
        number: opt_u256("block.number", &b.number, U256::from(20_000_000u64))?,
        timestamp: opt_u256(
            "block.timestamp",
            &b.timestamp,
            U256::from(1_700_000_000u64),
        )?,
        gas_limit: opt_u64("block.gas_limit", &b.gas_limit, MAX_GAS)?,
        basefee: opt_u64("block.basefee", &b.basefee, 0)?,
        coinbase: addr(
            "block.coinbase",
            &b.coinbase,
            "0x0000000000000000000000000000000000000000",
        )?,
        prevrandao: b
            .prevrandao
            .as_deref()
            .map_or(Ok(B256::ZERO), |p| util::b256("block.prevrandao", p))?,
        chain_id: opt_u64("block.chain_id", &b.chain_id, 1)?,
    };
    Ok(Plan {
        mode: input.mode,
        code,
        calldata,
        from,
        to,
        value: opt_u256("value", &input.value, U256::ZERO)?,
        gas_limit,
        state,
        block,
        hardfork: input.hardfork,
    })
}

pub fn execute(input: VmInput) -> ApiResult<VmOutput> {
    vm_run::run(&plan(input)?)
}

/// `evm.vm.execute` 1.0.0.
pub fn execute_v1() -> Api {
    Api::builder::<VmInput, VmOutput>("evm.vm.execute", "1.0.0")
        .summary("Run EVM bytecode against a state you supply")
        .description("Runs bytecode in revm, the interpreter used by Foundry and Reth, against the accounts and block you send, and returns the output, gas used, logs and every balance, nonce, code and storage slot the call changed. Modes: call a contract, or deploy init code. A revert or halt is a result with status `revert` or `halt`, not an error. Nothing is read from a node: state you do not send is empty, so a call to an address with no code does nothing. Gas is capped at 30,000,000 and memory at 16 MiB. KZG point evaluation (0x0a) is not available.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_NUMBER,
            &errors::VM_LIMIT_EXCEEDED,
            &errors::VM_INVALID_TRANSACTION,
        ])
        .vectors(include_str!("../../vectors/evm.vm.execute.v1.json"))
        .handler(execute)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn run(v: Value) -> ApiResult<VmOutput> {
        execute(serde_json::from_value(v).expect("input"))
    }

    // PUSH1 0 SLOAD PUSH1 1 ADD PUSH1 0 SSTORE STOP: slot 0 += 1.
    const BUMP: &str = "0x60005460010160005500";

    #[test]
    fn storage_change_reports_before_and_after() {
        let o = run(json!({"code": BUMP, "state": {
            "0x0000000000000000000000000000000000002000": {"storage": {"0": "9"}}}}))
        .unwrap();
        let c = &o
            .state_changes
            .iter()
            .find(|c| c.address.ends_with("2000"))
            .unwrap()
            .storage[0];
        assert!(c.before.ends_with("09") && c.after.ends_with("0a"));
    }

    #[test]
    fn same_input_same_output() {
        let i = json!({"code": BUMP});
        let a = serde_json::to_string(&run(i.clone()).unwrap()).unwrap();
        assert_eq!(a, serde_json::to_string(&run(i).unwrap()).unwrap());
    }

    #[test]
    fn state_does_not_leak_between_calls() {
        run(json!({"code": BUMP})).unwrap();
        let o = run(json!({"code": BUMP})).unwrap();
        let c = o
            .state_changes
            .iter()
            .find(|c| c.address.ends_with("2000"))
            .unwrap();
        assert!(c.storage[0].before.ends_with("00") && c.storage[0].after.ends_with("01"));
    }

    #[test]
    fn revert_is_a_result_not_an_error() {
        // PUSH1 0 PUSH1 0 REVERT
        let o = run(json!({"code": "0x60006000fd"})).unwrap();
        assert_eq!((o.status.as_str(), o.success), ("revert", false));
        assert!(o.logs.is_empty());
    }

    #[test]
    fn stack_underflow_halts() {
        let o = run(json!({"code": "0x01"})).unwrap();
        assert_eq!(o.status, "halt");
        assert_eq!(o.halt_reason.as_deref(), Some("StackUnderflow"));
    }

    #[test]
    fn memory_cap_halts_instead_of_allocating() {
        // PUSH1 0 PUSH4 0x10000000 MSTORE8: touches 256 MiB.
        let o = run(json!({"code": "0x6000631000000053"})).unwrap();
        assert_eq!(o.status, "halt");
    }

    #[test]
    fn code_and_calldata_limits() {
        let big = format!("0x{}", "00".repeat(MAX_CODE + 1));
        assert_eq!(
            run(json!({"code": big})).unwrap_err().code(),
            "evm.vm_limit_exceeded"
        );
        let cd = format!("0x{}", "00".repeat(MAX_CALLDATA + 1));
        assert_eq!(
            run(json!({"calldata": cd})).unwrap_err().code(),
            "evm.vm_limit_exceeded"
        );
        assert_eq!(
            run(json!({"gas_limit": "0"})).unwrap_err().code(),
            "evm.vm_limit_exceeded"
        );
    }

    #[test]
    fn slot_limit_and_duplicate_slot() {
        let slots: serde_json::Map<String, Value> = (0..=MAX_SLOTS)
            .map(|i| (i.to_string(), json!("1")))
            .collect();
        let r = run(
            json!({"state": {"0x0000000000000000000000000000000000002000": {"storage": slots}}}),
        );
        assert_eq!(r.unwrap_err().code(), "evm.vm_limit_exceeded");
        let r = run(
            json!({"state": {"0x0000000000000000000000000000000000002000": {"storage": {"1": "1", "0x1": "2"}}}}),
        );
        assert_eq!(r.unwrap_err().code(), "invalid_input");
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(serde_json::from_value::<VmInput>(json!({"nonsense": 1})).is_err());
    }

    #[test]
    fn create_returns_runtime_code_and_address() {
        // init code returning one byte 0xfe: PUSH1 fe PUSH1 0 MSTORE8 PUSH1 1 PUSH1 0 RETURN
        let o = run(json!({"mode": "create", "code": "0x60fe60005360016000f3"})).unwrap();
        assert_eq!(o.output, "0xfe");
        assert!(o.created_address.is_some());
    }
}
