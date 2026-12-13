//! The revm side of `evm.vm.execute`: build the in-memory state, run one
//! transaction, read the result.

use crate::errors;
use crate::util;
use crate::vm::{AccountChange, Hardfork, LogOutput, MAX_MEMORY, Mode, Plan, SlotChange, VmOutput};
use alloy_dyn_abi::{DynSolType, DynSolValue};
use alloy_primitives::{Address, KECCAK256_EMPTY, TxKind, U256, keccak256};
use fnchain_shared_core::{ApiError, ApiResult};
use revm::context::result::{EVMError, ExecutionResult, Output};
use revm::context::{BlockEnv, Context, TxEnv};
use revm::database::InMemoryDB;
use revm::primitives::hardfork::SpecId;
use revm::state::{AccountInfo, Bytecode};
use revm::{ExecuteEvm, MainBuilder, MainContext};
use std::collections::BTreeMap;

fn spec(h: Hardfork) -> SpecId {
    match h {
        Hardfork::London => SpecId::LONDON,
        Hardfork::Paris => SpecId::MERGE,
        Hardfork::Shanghai => SpecId::SHANGHAI,
        Hardfork::Cancun => SpecId::CANCUN,
        Hardfork::Prague => SpecId::PRAGUE,
        Hardfork::Osaka => SpecId::OSAKA,
    }
}

fn info(balance: U256, nonce: u64, code: &[u8]) -> AccountInfo {
    if code.is_empty() {
        AccountInfo {
            balance,
            nonce,
            ..AccountInfo::default()
        }
    } else {
        AccountInfo {
            balance,
            nonce,
            code_hash: keccak256(code),
            code: Some(Bytecode::new_raw(code.to_vec().into())),
            ..AccountInfo::default()
        }
    }
}

fn word(v: U256) -> String {
    util::hex0x(&v.to_be_bytes::<32>())
}

fn panic_text(code: U256) -> String {
    let what = match code.try_into().unwrap_or(0xffu64) {
        0x00 => "generic compiler panic",
        0x01 => "assertion failed",
        0x11 => "arithmetic overflow or underflow",
        0x12 => "division or modulo by zero",
        0x21 => "invalid enum conversion",
        0x22 => "incorrectly encoded storage byte array",
        0x31 => "pop on an empty array",
        0x32 => "array index out of bounds",
        0x41 => "too much memory allocated",
        0x51 => "call to a zero-initialized function pointer",
        _ => "unknown panic code",
    };
    format!("Panic({code:#x}): {what}")
}

/// Decode `Error(string)` and `Panic(uint256)` revert data.
fn revert_reason(data: &[u8]) -> Option<String> {
    if data.len() < 4 {
        return None;
    }
    let (sel, rest) = data.split_at(4);
    match sel {
        [0x08, 0xc3, 0x79, 0xa0] => match DynSolType::String.abi_decode(rest) {
            Ok(DynSolValue::String(s)) => Some(s),
            _ => None,
        },
        [0x4e, 0x48, 0x7b, 0x71] => match DynSolType::Uint(256).abi_decode(rest) {
            Ok(DynSolValue::Uint(n, _)) => Some(panic_text(n)),
            _ => None,
        },
        _ => None,
    }
}

fn halt_name(reason: &impl std::fmt::Debug) -> String {
    let s = format!("{reason:?}");
    s.split(['(', ' ', '{']).next().unwrap_or(&s).to_string()
}

fn bad_tx(e: impl std::fmt::Debug) -> ApiError {
    ApiError::new(
        &errors::VM_INVALID_TRANSACTION,
        format!("The call cannot start: {e:?}."),
    )
}

pub fn run(p: &Plan) -> ApiResult<VmOutput> {
    let mut db = InMemoryDB::default();
    let mut before: BTreeMap<Address, (U256, u64, Vec<u8>)> = BTreeMap::new();
    for (addr, a) in &p.state {
        before.insert(*addr, (a.balance, a.nonce, a.code.to_vec()));
    }
    // `code` in call mode replaces the code at `to`.
    if p.mode == Mode::Call
        && let Some(code) = &p.code
    {
        let e = before.entry(p.to).or_insert((U256::ZERO, 0, Vec::new()));
        e.2 = code.to_vec();
    }
    for (addr, (balance, nonce, code)) in &before {
        db.insert_account_info(*addr, info(*balance, *nonce, code));
    }
    for (addr, a) in &p.state {
        for (k, v) in &a.storage {
            db.insert_account_storage(*addr, *k, *v)
                .map_err(|e| ApiError::internal(format!("state: {e:?}")))?;
        }
    }
    let nonce = before.get(&p.from).map_or(0, |a| a.1);

    let block = &p.block;
    let ctx = Context::mainnet()
        .with_db(db)
        .modify_cfg_chained(|c| {
            c.spec = spec(p.hardfork);
            c.chain_id = block.chain_id;
            c.memory_limit = MAX_MEMORY;
            c.disable_eip3607 = true;
            c.tx_gas_limit_cap = Some(p.gas_limit.max(1));
        })
        .with_block(BlockEnv {
            number: block.number,
            beneficiary: block.coinbase,
            timestamp: block.timestamp,
            gas_limit: block.gas_limit,
            basefee: block.basefee,
            prevrandao: Some(block.prevrandao),
            ..BlockEnv::default()
        });
    let mut evm = ctx.build_mainnet();

    let (kind, data) = match p.mode {
        Mode::Call => (TxKind::Call(p.to), p.calldata.clone()),
        Mode::Create => {
            let mut init = p.code.clone().unwrap_or_default().to_vec();
            init.extend_from_slice(&p.calldata);
            (TxKind::Create, init.into())
        }
    };
    let tx = TxEnv::builder()
        .caller(p.from)
        .kind(kind)
        .data(data)
        .value(p.value)
        .gas_limit(p.gas_limit)
        .gas_price(0)
        .nonce(nonce)
        .chain_id(Some(block.chain_id))
        .build()
        .map_err(bad_tx)?;
    let res = evm.transact(tx).map_err(|e| match e {
        EVMError::Transaction(t) => bad_tx(t),
        other => ApiError::internal(format!("vm: {other:?}")),
    })?;
    let result = res.result;
    let state = res.state;

    let mut out = VmOutput {
        status: String::new(),
        success: false,
        output: "0x".into(),
        gas_used: String::new(),
        gas_refunded: String::new(),
        revert_reason: None,
        halt_reason: None,
        logs: vec![],
        created_address: None,
        state_changes: vec![],
        summary: String::new(),
    };
    let logs_of = |logs: &[alloy_primitives::Log]| -> Vec<LogOutput> {
        logs.iter()
            .map(|l| LogOutput {
                address: util::hex0x(l.address.as_slice()),
                topics: l
                    .data
                    .topics()
                    .iter()
                    .map(|t| util::hex0x(t.as_slice()))
                    .collect(),
                data: util::hex0x(&l.data.data),
            })
            .collect()
    };
    match &result {
        ExecutionResult::Success {
            gas, logs, output, ..
        } => {
            out.status = "success".into();
            out.success = true;
            out.gas_used = gas.tx_gas_used().to_string();
            out.gas_refunded = gas.final_refunded().to_string();
            out.logs = logs_of(logs);
            match output {
                Output::Call(b) => out.output = util::hex0x(b),
                Output::Create(b, addr) => {
                    out.output = util::hex0x(b);
                    out.created_address = addr.map(|a| util::hex0x(a.as_slice()));
                }
            }
        }
        ExecutionResult::Revert { gas, logs, output } => {
            out.status = "revert".into();
            out.gas_used = gas.tx_gas_used().to_string();
            out.gas_refunded = gas.final_refunded().to_string();
            out.logs = logs_of(logs);
            out.output = util::hex0x(output);
            out.revert_reason = revert_reason(output);
        }
        ExecutionResult::Halt { reason, gas, logs } => {
            out.status = "halt".into();
            out.gas_used = gas.tx_gas_used().to_string();
            out.gas_refunded = gas.final_refunded().to_string();
            out.logs = logs_of(logs);
            out.halt_reason = Some(halt_name(reason));
        }
    }

    let mut changes = Vec::new();
    for (addr, acct) in &state {
        let (b_bal, b_nonce, b_code) = before.get(addr).cloned().unwrap_or((U256::ZERO, 0, vec![]));
        let b_hash = if b_code.is_empty() {
            KECCAK256_EMPTY
        } else {
            keccak256(&b_code)
        };
        let mut c = AccountChange {
            address: util::hex0x(addr.as_slice()),
            balance_before: None,
            balance_after: None,
            nonce_before: None,
            nonce_after: None,
            code_after: None,
            created: acct.is_created(),
            selfdestructed: acct.is_selfdestructed(),
            storage: vec![],
        };
        if acct.info.balance != b_bal {
            c.balance_before = Some(b_bal.to_string());
            c.balance_after = Some(acct.info.balance.to_string());
        }
        if acct.info.nonce != b_nonce {
            c.nonce_before = Some(b_nonce.to_string());
            c.nonce_after = Some(acct.info.nonce.to_string());
        }
        if acct.info.code_hash != b_hash && !acct.is_selfdestructed() {
            let code = acct
                .info
                .code
                .as_ref()
                .map(|c| c.original_bytes())
                .unwrap_or_default();
            c.code_after = Some(util::hex0x(&code));
        }
        let mut slots: Vec<(&U256, &revm::state::EvmStorageSlot)> = acct.storage.iter().collect();
        slots.sort_by_key(|(k, _)| **k);
        for (k, s) in slots {
            if s.present_value != s.original_value {
                c.storage.push(SlotChange {
                    slot: word(*k),
                    before: word(s.original_value),
                    after: word(s.present_value),
                });
            }
        }
        let changed = c.balance_after.is_some()
            || c.nonce_after.is_some()
            || c.code_after.is_some()
            || c.created
            || c.selfdestructed
            || !c.storage.is_empty();
        if changed {
            changes.push(c);
        }
    }
    changes.sort_by(|a, b| a.address.cmp(&b.address));
    out.state_changes = changes;
    out.summary = match out.status.as_str() {
        "success" => format!(
            "Succeeded, {} gas used, {} log(s).",
            out.gas_used,
            out.logs.len()
        ),
        "revert" => format!(
            "Reverted{}, {} gas used.",
            out.revert_reason
                .as_ref()
                .map_or(String::new(), |r| format!(": {r}")),
            out.gas_used
        ),
        _ => format!(
            "Halted: {}, {} gas used.",
            out.halt_reason.clone().unwrap_or_default(),
            out.gas_used
        ),
    };
    Ok(out)
}
