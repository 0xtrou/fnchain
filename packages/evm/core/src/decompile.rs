//! `evm.bytecode.decompile`: an honest, selector-and-control-flow reading of runtime
//! bytecode.
//!
//! It does not recover Solidity source. From the bytecode alone it returns:
//! - the function selectors in the dispatcher and the offset of each function;
//! - for each function: the constant storage slots it reads and writes, whether
//!   it accesses slots that are computed at run time (mappings, dynamic arrays),
//!   the event topics it emits, whether it makes external calls, creates
//!   contracts or can self-destruct, whether it rejects ether, and a mutability
//!   guess (`view`, `nonpayable`, `payable`);
//! - whole-contract facts: proxy storage slots (EIP-1967, EIP-1822), `DELEGATECALL`,
//!   `SELFDESTRUCT`, `CREATE`, `CREATE2`, and the compiler metadata trailer;
//! - a pseudo-Solidity outline with one stub per function and those facts as comments.
//!
//! Names come from, in order: the ABI you send, the signatures you send, and a
//! small built-in table of standard ERC-20, ERC-721, ERC-1155, Ownable, proxy
//! and similar signatures (marked `standard`: a selector match, not a proof).
//! Selectors with no name stay unnamed. Parameter types, return types and
//! function bodies are not recovered.

use crate::flow::{self, Facts, Program};
use crate::{abi, bytecode, errors, util};
use alloy_primitives::{U256, keccak256};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;
use std::collections::{BTreeMap, BTreeSet};

/// Largest runtime bytecode accepted, in bytes.
pub const MAX_CODE: usize = 49_152;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DecompileInput {
    /// Runtime bytecode as 0x hex, for example the result of eth_getCode.
    pub bytecode: String,
    /// Optional JSON ABI (array, fragment or compiler artifact) used to name selectors, events and parameters.
    #[serde(default)]
    pub abi: Option<Value>,
    /// Optional function signatures such as `transfer(address,uint256)`, used to name selectors.
    #[serde(default)]
    pub signatures: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FunctionInfo {
    /// 4-byte selector, 0x hex.
    pub selector: String,
    /// Signature when a name was found, for example `transfer(address,uint256)`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// `abi`, `signatures`, `standard` or `none`.
    pub name_source: String,
    /// Byte offset of the function's first instruction.
    pub entry: usize,
    /// `view` (no state change reachable), `nonpayable` or `payable`. A guess from the code paths.
    pub state_mutability: String,
    /// Constant storage slots read, as 0x hex.
    pub reads: Vec<String>,
    /// Constant storage slots written, as 0x hex.
    pub writes: Vec<String>,
    /// Some storage access uses a slot computed at run time (a mapping or dynamic array).
    pub dynamic_storage_access: bool,
    /// Topic 0 of every event the function can emit.
    pub emits: Vec<String>,
    /// External operations reachable: `call`, `staticcall`, `delegatecall`, `callcode`, `create`, `create2`, `selfdestruct`.
    pub operations: Vec<String>,
    /// The walk hit its step limit, so the lists may be incomplete.
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EventInfo {
    /// Topic 0, 0x hex.
    pub topic0: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Selectors of the functions that can emit it.
    pub emitted_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Features {
    pub delegatecall: bool,
    pub selfdestruct: bool,
    pub create: bool,
    pub create2: bool,
    /// Storage slots of known proxy standards that the code contains: `eip1967.implementation`, `eip1967.admin`, `eip1967.beacon`, `eip1822.proxiable`.
    pub proxy_slots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DecompileOutput {
    pub code_size: usize,
    /// Decoded CBOR metadata trailer (compiler version, metadata hash), when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Map<String, Value>>,
    pub functions: Vec<FunctionInfo>,
    pub events: Vec<EventInfo>,
    pub features: Features,
    /// Union of constant storage slots over all functions.
    pub storage_slots: Vec<String>,
    /// Pseudo-Solidity outline. Not compilable.
    pub pseudo_source: String,
    pub summary: String,
}

const STANDARD_FUNCTIONS: &[&str] = &[
    "name()",
    "symbol()",
    "decimals()",
    "totalSupply()",
    "balanceOf(address)",
    "transfer(address,uint256)",
    "transferFrom(address,address,uint256)",
    "approve(address,uint256)",
    "allowance(address,address)",
    "increaseAllowance(address,uint256)",
    "decreaseAllowance(address,uint256)",
    "permit(address,address,uint256,uint256,uint8,bytes32,bytes32)",
    "nonces(address)",
    "DOMAIN_SEPARATOR()",
    "ownerOf(uint256)",
    "safeTransferFrom(address,address,uint256)",
    "safeTransferFrom(address,address,uint256,bytes)",
    "setApprovalForAll(address,bool)",
    "getApproved(uint256)",
    "isApprovedForAll(address,address)",
    "tokenURI(uint256)",
    "supportsInterface(bytes4)",
    "balanceOfBatch(address[],uint256[])",
    "safeBatchTransferFrom(address,address,uint256[],uint256[],bytes)",
    "uri(uint256)",
    "owner()",
    "transferOwnership(address)",
    "renounceOwnership()",
    "paused()",
    "pause()",
    "unpause()",
    "hasRole(bytes32,address)",
    "grantRole(bytes32,address)",
    "revokeRole(bytes32,address)",
    "renounceRole(bytes32,address)",
    "getRoleAdmin(bytes32)",
    "implementation()",
    "upgradeTo(address)",
    "upgradeToAndCall(address,bytes)",
    "admin()",
    "changeAdmin(address)",
    "proxiableUUID()",
    "initialize()",
    "multicall(bytes[])",
    "asset()",
    "totalAssets()",
    "deposit(uint256,address)",
    "withdraw(uint256,address,address)",
    "redeem(uint256,address,address)",
    "convertToShares(uint256)",
    "convertToAssets(uint256)",
    "deposit()",
    "withdraw(uint256)",
];

const STANDARD_EVENTS: &[&str] = &[
    "Transfer(address,address,uint256)",
    "Approval(address,address,uint256)",
    "ApprovalForAll(address,address,bool)",
    "OwnershipTransferred(address,address)",
    "Upgraded(address)",
    "AdminChanged(address,address)",
    "BeaconUpgraded(address)",
    "Paused(address)",
    "Unpaused(address)",
    "RoleGranted(bytes32,address,address)",
    "RoleRevoked(bytes32,address,address)",
    "RoleAdminChanged(bytes32,bytes32,bytes32)",
    "TransferSingle(address,address,address,uint256,uint256)",
    "TransferBatch(address,address,address,uint256[],uint256[])",
    "Deposit(address,uint256)",
    "Withdrawal(address,uint256)",
    "Deposit(address,address,uint256,uint256)",
    "Withdraw(address,address,address,uint256,uint256)",
];

const PROXY_SLOTS: &[(&str, &str)] = &[
    (
        "eip1967.implementation",
        "360894a13ba1a3210667c828492db98dca3e2076cc3735a920a3ca505d382bbc",
    ),
    (
        "eip1967.admin",
        "b53127684a568b3173ae13b9f8a6016e243e63b6e8ee1178d6a717850b5d6103",
    ),
    (
        "eip1967.beacon",
        "a3f0ad74e5423aebfd80d3ef4346578335a9a72aeaee59ff6cb3582b35133d50",
    ),
    (
        "eip1822.proxiable",
        "c5f16f0fcc639fa48a6947836d9850f504798523bf8c9a3a87d5876cf622bcf7",
    ),
];

type Names = BTreeMap<[u8; 4], (String, &'static str)>;

fn selector(sig: &str) -> [u8; 4] {
    let h = keccak256(sig.as_bytes());
    [h[0], h[1], h[2], h[3]]
}

/// Lowest-priority names first, so a better source overwrites a worse one.
fn function_names(input: &DecompileInput) -> ApiResult<Names> {
    let mut names = Names::new();
    for s in STANDARD_FUNCTIONS {
        names.insert(selector(s), ((*s).to_string(), "standard"));
    }
    for (i, s) in input.signatures.iter().enumerate() {
        let f = abi::function_from_signature(&format!("signatures[{i}]"), s)?;
        names.insert(f.selector().0, (f.signature(), "signatures"));
    }
    if let Some(a) = &input.abi {
        for f in abi::functions_from_abi("abi", a)? {
            names.insert(f.selector().0, (f.signature(), "abi"));
        }
    }
    Ok(names)
}

fn event_names(input: &DecompileInput) -> BTreeMap<U256, String> {
    let mut out = BTreeMap::new();
    let key = |sig: &str| U256::from_be_bytes(keccak256(sig.as_bytes()).0);
    for s in STANDARD_EVENTS {
        out.insert(key(s), (*s).to_string());
    }
    let items: Vec<&Value> = match &input.abi {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(Value::Object(m)) => m
            .get("abi")
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    for item in items {
        if item.get("type").and_then(Value::as_str) != Some("event") {
            continue;
        }
        if let Ok(e) = serde_json::from_value::<alloy_json_abi::Event>(item.clone()) {
            out.insert(U256::from_be_bytes(e.selector().0), e.signature());
        }
    }
    out
}

fn slot_hex(v: &U256) -> String {
    format!("0x{v:x}")
}

fn topic_hex(v: &U256) -> String {
    util::hex0x(&v.to_be_bytes::<32>())
}

fn op_name(op: u8) -> &'static str {
    match op {
        0xf0 => "create",
        0xf1 => "call",
        0xf2 => "callcode",
        0xf4 => "delegatecall",
        0xf5 => "create2",
        0xfa => "staticcall",
        _ => "selfdestruct",
    }
}

fn mutability(f: &Facts) -> &'static str {
    let writes = !f.writes.is_empty()
        || f.dynamic_writes
        || !f.events.is_empty()
        || f.ops
            .iter()
            .any(|o| matches!(o, 0xf0 | 0xf1 | 0xf2 | 0xf4 | 0xf5 | 0xff));
    // Solidity makes every function that is not payable revert on call value,
    // so a function that accepts value is payable even when it does nothing.
    match (writes, f.rejects_value) {
        (_, false) => "payable",
        (true, true) => "nonpayable",
        (false, true) => "view",
    }
}

fn outline(out: &DecompileOutput, events: &BTreeMap<U256, String>) -> String {
    let mut s = String::new();
    s.push_str("// Outline from bytecode by Snapfzz evm.bytecode.decompile. Selector and control-flow level:\n");
    s.push_str("// parameter types, return types and bodies are not recovered. Not compilable.\n");
    if let Some(m) = &out.metadata
        && let Some(v) = m.get("solc").or_else(|| m.get("vyper"))
    {
        s.push_str(&format!(
            "// compiler: {}\n",
            v.to_string().trim_matches('"')
        ));
    }
    s.push_str("contract Decompiled {\n");
    for e in &out.events {
        let name = e
            .signature
            .clone()
            .unwrap_or_else(|| format!("unknown event, topic0 {}", e.topic0));
        s.push_str(&format!("    // event {name}\n"));
    }
    if !out.events.is_empty() {
        s.push('\n');
    }
    for f in &out.functions {
        let head = match &f.signature {
            Some(sig) => sig.clone(),
            None => format!("fn_{}(/* parameters unknown */)", &f.selector[2..]),
        };
        let mut_word = if f.state_mutability == "nonpayable" {
            String::new()
        } else {
            format!(" {}", f.state_mutability)
        };
        s.push_str(&format!(
            "    function {head} external{mut_word} {{ // selector {}, entry 0x{:x}\n",
            f.selector, f.entry
        ));
        if !f.reads.is_empty() {
            s.push_str(&format!("        // reads slot {}\n", f.reads.join(", ")));
        }
        if !f.writes.is_empty() {
            s.push_str(&format!("        // writes slot {}\n", f.writes.join(", ")));
        }
        if f.dynamic_storage_access {
            s.push_str("        // accesses computed slots (mapping or dynamic array)\n");
        }
        for t in &f.emits {
            let n = U256::from_be_slice(&util::hex_bytes("t", t).unwrap_or_default());
            let name = events
                .get(&n)
                .cloned()
                .unwrap_or_else(|| format!("topic0 {t}"));
            s.push_str(&format!("        // emits {name}\n"));
        }
        if !f.operations.is_empty() {
            s.push_str(&format!("        // uses {}\n", f.operations.join(", ")));
        }
        if f.truncated {
            s.push_str("        // analysis stopped at its step limit\n");
        }
        s.push_str("    }\n");
    }
    s.push_str("}\n");
    s
}

pub fn decompile(input: DecompileInput) -> ApiResult<DecompileOutput> {
    let code = util::hex_bytes("bytecode", &input.bytecode)?;
    if code.is_empty() || code.len() > MAX_CODE {
        return Err(ApiError::of(&errors::BYTECODE_TOO_LARGE).with_field("bytecode"));
    }
    let names = function_names(&input)?;
    let ev_names = event_names(&input);
    let program = Program::new(&code);
    let entries = flow::dispatcher(&program);
    let mut functions = Vec::new();
    let mut slots: BTreeSet<U256> = BTreeSet::new();
    let mut emitted: BTreeMap<U256, Vec<String>> = BTreeMap::new();
    for e in &entries {
        let facts = flow::explore(&program, e.entry, flow::BUDGET);
        let sel = util::hex0x(&e.selector);
        for t in &facts.events {
            emitted.entry(*t).or_default().push(sel.clone());
        }
        slots.extend(facts.reads.iter().chain(facts.writes.iter()));
        let (signature, name_source) = match names.get(&e.selector) {
            Some((sig, src)) => (Some(sig.clone()), (*src).to_string()),
            None => (None, "none".to_string()),
        };
        functions.push(FunctionInfo {
            selector: sel,
            signature,
            name_source,
            entry: e.entry,
            state_mutability: mutability(&facts).into(),
            reads: facts.reads.iter().map(slot_hex).collect(),
            writes: facts.writes.iter().map(slot_hex).collect(),
            dynamic_storage_access: facts.dynamic_reads || facts.dynamic_writes,
            emits: facts.events.iter().map(topic_hex).collect(),
            operations: facts.ops.iter().map(|o| op_name(*o).to_string()).collect(),
            truncated: facts.truncated,
        });
    }
    let events: Vec<EventInfo> = emitted
        .into_iter()
        .map(|(t, by)| EventInfo {
            topic0: topic_hex(&t),
            signature: ev_names.get(&t).cloned(),
            emitted_by: by,
        })
        .collect();
    let has = |op: u8| program.instrs.iter().any(|i| i.op == op);
    let pushed: BTreeSet<String> = program
        .instrs
        .iter()
        .filter(|i| i.op == 0x7f)
        .map(|i| util::hex0x(&i.data).trim_start_matches("0x").to_string())
        .collect();
    let features = Features {
        delegatecall: has(0xf4),
        selfdestruct: has(0xff),
        create: has(0xf0),
        create2: has(0xf5),
        proxy_slots: PROXY_SLOTS
            .iter()
            .filter(|(_, v)| pushed.contains(*v))
            .map(|(n, _)| (*n).to_string())
            .collect(),
    };
    let named = functions.iter().filter(|f| f.signature.is_some()).count();
    let mut out = DecompileOutput {
        code_size: code.len(),
        metadata: bytecode::trailer(&code).map(|t| t.fields),
        summary: format!(
            "{} function selector(s) found, {named} named; {} event topic(s); {} constant storage slot(s).",
            functions.len(),
            events.len(),
            slots.len()
        ),
        functions,
        events,
        features,
        storage_slots: slots.iter().map(slot_hex).collect(),
        pseudo_source: String::new(),
    };
    out.pseudo_source = outline(&out, &ev_names);
    Ok(out)
}

/// `evm.bytecode.decompile` 1.0.0.
pub fn decompile_v1() -> Api {
    Api::builder::<DecompileInput, DecompileOutput>("evm.bytecode.decompile", "1.0.0")
        .summary("Decompile runtime bytecode to a function outline")
        .description("Reads runtime bytecode at selector and control-flow level. Returns the function selectors in the dispatcher with their entry offsets; for each function the constant storage slots it reads and writes, event topics it emits, external calls it can make and a mutability guess; whole-contract facts (proxy slots, DELEGATECALL, SELFDESTRUCT, CREATE); the compiler metadata trailer; and a pseudo-Solidity outline. It does not recover source, parameter types or bodies. Selectors are named from your ABI or signatures, then from a built-in table of standard ERC-20, ERC-721, ERC-1155, Ownable and proxy signatures, which marks a selector match and is not proof the contract implements the standard. Runs in the Worker; no container.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::BYTECODE_TOO_LARGE,
            &errors::INVALID_ABI,
            &errors::TYPE_TOO_COMPLEX,
        ])
        .vectors(include_str!("../../vectors/evm.bytecode.decompile.v1.json"))
        .handler(decompile)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRANSFER_TOPIC: &str = "ddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";

    /// A dispatcher for transfer(address,uint256) whose body has a callvalue
    /// guard, an SSTORE to slot 1 and a LOG1 of the Transfer topic.
    fn code() -> String {
        let hex = format!(
            "6000 35 60e0 1c 80 63a9059cbb 14 6012 57 0000 \
             5b 34 15 601c 57 6000 80 fd \
             5b 602a 6001 55 7f{TRANSFER_TOPIC} 6000 6000 a1 00"
        );
        hex.replace(' ', "")
    }

    #[test]
    fn names_a_standard_selector_and_reports_its_effects() {
        let o = decompile(DecompileInput {
            bytecode: format!("0x{}", code()),
            abi: None,
            signatures: vec![],
        })
        .unwrap();
        assert_eq!(o.functions.len(), 1);
        let f = &o.functions[0];
        assert_eq!(f.selector, "0xa9059cbb");
        assert_eq!(f.signature.as_deref(), Some("transfer(address,uint256)"));
        assert_eq!(f.name_source, "standard");
        assert_eq!(f.writes, vec!["0x1"]);
        assert_eq!(f.emits, vec![format!("0x{TRANSFER_TOPIC}")]);
        assert_eq!(
            o.events[0].signature.as_deref(),
            Some("Transfer(address,address,uint256)")
        );
        assert_eq!(f.state_mutability, "nonpayable");
        assert!(
            o.pseudo_source
                .contains("function transfer(address,uint256) external")
        );
    }

    #[test]
    fn abi_names_win_over_the_standard_table() {
        let o = decompile(DecompileInput {
            bytecode: format!("0x{}", code()),
            abi: Some(serde_json::json!([{ "type": "function", "name": "transfer", "stateMutability": "nonpayable",
                "inputs": [{ "name": "to", "type": "address" }, { "name": "v", "type": "uint256" }], "outputs": [] }])),
            signatures: vec![],
        })
        .unwrap();
        assert_eq!(o.functions[0].name_source, "abi");
    }

    #[test]
    fn rejects_empty_big_and_bad_hex() {
        let run = |b: &str| {
            decompile(DecompileInput {
                bytecode: b.into(),
                abi: None,
                signatures: vec![],
            })
            .unwrap_err()
            .code()
        };
        assert_eq!(run("0x"), "evm.bytecode_too_large");
        assert_eq!(run("6080"), "evm.invalid_hex");
        assert_eq!(
            run(&format!("0x{}", "00".repeat(MAX_CODE + 1))),
            "evm.bytecode_too_large"
        );
    }

    #[test]
    fn proxy_slot_and_selfdestruct_are_features() {
        let mut c = vec![0x7f];
        c.extend(alloy_primitives::hex::decode(PROXY_SLOTS[0].1).unwrap());
        c.extend([0x54, 0xff]);
        let o = decompile(DecompileInput {
            bytecode: util::hex0x(&c),
            abi: None,
            signatures: vec![],
        })
        .unwrap();
        assert_eq!(o.features.proxy_slots, vec!["eip1967.implementation"]);
        assert!(o.features.selfdestruct && !o.features.delegatecall);
        assert!(o.functions.is_empty());
    }
}
