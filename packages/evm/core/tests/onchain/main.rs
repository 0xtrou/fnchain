//! On-chain checks for the EVM APIs that read a node, against contracts we wrote
//! (`packages/contracts/evm/fixtures/contracts`) on a local anvil chain.
//!
//! The test needs the Foundry toolchain (`anvil` and `forge`) and is skipped,
//! with a message, when either is missing. It
//!
//! 1. builds the contracts and puts them on a fresh anvil chain (chain id 1),
//! 2. runs each API through a node port that talks to that chain and records
//!    every call, and
//! 3. checks every answer against the chain itself (a contract call, a proof
//!    the node produced), not against the code under test.
//!
//! With `FNCHAIN_RECORD_VECTORS=1` it also writes the recorded calls into the
//! golden vectors (`packages/evm/vectors`, entries named `chain-*` and `gen-*`),
//! which `cargo test` then replays offline. Run it with:
//!
//! ```text
//! FNCHAIN_RECORD_VECTORS=1 cargo test -p fnchain-evm-core --test onchain -- --nocapture
//! ```

mod cases_aa_abi;
mod cases_fee_sig;
mod cases_proof;
mod harness;

use fnchain_contracts::{Address, evm};
use fnchain_evm_core::{abi, util};
use fnchain_shared_core::ApiError;
use fnchain_shared_engine::Ctx;
use harness::{Chain, LiveRpc, find_tool};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::LazyLock;

pub const WALLET: &str = "0x0000000000000000000000000000000000001271";
pub const STORAGE: &str = "0x0000000000000000000000000000000000005702";
// Where the mocks go: the real contracts' addresses, from packages/contracts.
fn lower(a: Option<Address>) -> String {
    format!("{:#x}", a.expect("address in packages/contracts"))
}
pub static OP_ORACLE: LazyLock<String> =
    LazyLock::new(|| lower(evm::OP_GAS_PRICE_ORACLE.address("10")));
pub static SCROLL_ORACLE: LazyLock<String> =
    LazyLock::new(|| lower(evm::SCROLL_L1_GAS_PRICE_ORACLE.address("534352")));
pub static NODE_INTERFACE: LazyLock<String> =
    LazyLock::new(|| lower(evm::ARBITRUM_NODE_INTERFACE.address("42161")));
pub static EP06: LazyLock<String> = LazyLock::new(|| lower(evm::ENTRYPOINT_V0_6.everywhere));
pub static EP07: LazyLock<String> = LazyLock::new(|| lower(evm::ENTRYPOINT_V0_7.everywhere));

// The `source` notes of recorded vectors keep the path the fixtures had when they were
// recorded (packages/evm/testdata), so that recording again leaves the vectors byte-identical
// (ADR-051); the fixtures now live in packages/contracts/evm/fixtures.

/// Vector name prefixes this test owns; everything else in a vector file is hand-written.
const OWNED: [&str; 2] = ["chain-", "gen-"];

pub struct Lab {
    pub chain: Rc<Chain>,
    /// The dev accounts anvil unlocks.
    pub accounts: Vec<String>,
    vectors: RefCell<BTreeMap<String, Vec<Value>>>,
}

impl Lab {
    /// Run an API through the recording node port.
    pub fn run(&self, api: &str, input: Value) -> (Result<Value, ApiError>, Vec<Value>) {
        let (port, log) = LiveRpc::new(&self.chain);
        let ctx = Ctx::new("req_onchain", port);
        let out =
            futures::executor::block_on(fnchain_evm_core::engine().dispatch(api, 1, input, ctx))
                .map(|(v, _)| v);
        let calls = log.borrow().clone();
        (out, calls)
    }

    fn keep(
        &self,
        api: &str,
        name: &str,
        input: Value,
        source: &str,
        res: &Result<Value, ApiError>,
        rpc: Vec<Value>,
    ) {
        let mut v = json!({ "name": name, "input": input, "source": source });
        match res {
            Ok(o) => v["output"] = o.clone(),
            Err(e) => v["error"] = json!(e.code()),
        }
        if !rpc.is_empty() {
            v["rpc"] = json!(rpc);
        }
        self.vectors
            .borrow_mut()
            .entry(api.into())
            .or_default()
            .push(v);
    }

    /// Run, require success, keep the vector, return the output.
    pub fn ok(&self, api: &str, name: &str, input: Value, source: &str) -> Value {
        let (res, rpc) = self.run(api, input.clone());
        let out = res.unwrap_or_else(|e| panic!("{api} {name}: {} {}", e.code(), e.message));
        self.keep(api, name, input, source, &Ok(out.clone()), rpc);
        out
    }

    /// Run, require this error code, keep the vector.
    pub fn err(&self, api: &str, name: &str, input: Value, source: &str, code: &str) {
        let (res, rpc) = self.run(api, input.clone());
        let e = res.expect_err(name);
        assert_eq!(e.code(), code, "{api} {name}: {}", e.message);
        self.keep(api, name, input, source, &Err(e), rpc);
    }

    /// Send a transaction from account 0.
    pub fn send(&self, to: &str, sig: &str, args: Value) {
        self.chain
            .send(&self.accounts[0], to, &call_data(sig, args));
    }

    /// `eth_call` and return the raw result hex.
    pub fn view(&self, to: &str, sig: &str, args: Value) -> String {
        let r = self.chain.ok(
            "eth_call",
            json!([{ "to": to, "data": call_data(sig, args) }, "latest"]),
        );
        r.as_str().expect("hex").to_string()
    }
}

/// ABI-encoded call data for `sig` with JSON `args`.
pub fn call_data(sig: &str, args: Value) -> String {
    let f = abi::function_from_signature("sig", sig).expect("signature");
    let args = args.as_array().expect("args array").clone();
    util::hex0x(&abi::encode_call(&f, &args, "args").expect("encode"))
}

fn contracts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/evm/fixtures")
}

fn runtime_code(name: &str) -> String {
    let p = contracts_dir().join(format!("out/{name}.sol/{name}.json"));
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(&p).expect("forge output")).expect("json");
    format!(
        "0x{}",
        v["deployedBytecode"]["object"]
            .as_str()
            .expect("bytecode")
            .trim_start_matches("0x")
    )
}

pub fn contract_abi(name: &str) -> Value {
    let p = contracts_dir().join(format!("out/{name}.sol/{name}.json"));
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(&p).expect("forge output")).expect("json");
    v["abi"].clone()
}

fn vectors_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../vectors")
}

/// Replace the entries this test owns in each vector file, keep the rest.
fn write_vectors(lab: &Lab) {
    for (api, fresh) in lab.vectors.borrow().iter() {
        let path = vectors_dir().join(format!("{api}.v1.json"));
        let mut all: Vec<Value> = match std::fs::read_to_string(&path) {
            Ok(t) => serde_json::from_str(&t).expect("vector file"),
            Err(_) => Vec::new(),
        };
        all.retain(|v| {
            let n = v["name"].as_str().unwrap_or_default();
            !OWNED.iter().any(|p| n.starts_with(p))
        });
        all.extend(fresh.iter().cloned());
        std::fs::write(&path, one_per_line(&all)).expect("write vectors");
        eprintln!("recorded {} vectors into {}", fresh.len(), path.display());
    }
}

#[test]
fn apis_against_our_contracts_on_anvil() {
    let (Some(anvil), Some(forge)) = (find_tool("anvil"), find_tool("forge")) else {
        eprintln!(
            "SKIPPED: the on-chain tests need Foundry (anvil and forge). Install it with `foundryup` \
             (https://getfoundry.sh), or point FNCHAIN_FOUNDRY_BIN at its bin directory."
        );
        return;
    };
    let built = Command::new(forge)
        .args(["build", "--root"])
        .arg(contracts_dir())
        .output()
        .expect("run forge");
    assert!(
        built.status.success(),
        "forge build failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );

    let chain = Rc::new(Chain::start(&anvil));
    let accounts: Vec<String> = chain
        .ok("eth_accounts", json!([]))
        .as_array()
        .expect("accounts")
        .iter()
        .map(|a| a.as_str().expect("account").to_string())
        .collect();
    let lab = Lab {
        chain: chain.clone(),
        accounts,
        vectors: RefCell::new(BTreeMap::new()),
    };

    for (addr, name) in [
        (WALLET, "Wallet1271"),
        (STORAGE, "StorageFixture"),
        (OP_ORACLE.as_str(), "L1FeeOracleMock"),
        (SCROLL_ORACLE.as_str(), "L1FeeOracleMock"),
        (NODE_INTERFACE.as_str(), "NodeInterfaceMock"),
        (EP06.as_str(), "EntryPointV06"),
        (EP07.as_str(), "EntryPointV07"),
    ] {
        chain.set_code(addr, &runtime_code(name));
    }
    let owner = lab.accounts[0].clone();
    lab.send(WALLET, "setOwner(address)", json!([owner]));
    lab.send(STORAGE, "set(uint256,address)", json!(["42", owner]));
    lab.send(
        STORAGE,
        "setBalance(address,uint256)",
        json!([lab.accounts[1], "1000"]),
    );

    cases_fee_sig::run(&lab);
    cases_proof::run(&lab);
    cases_aa_abi::run(&lab);

    if std::env::var_os("FNCHAIN_RECORD_VECTORS").is_some() {
        write_vectors(&lab);
    }
}

/// One vector per line keeps large vector files under the line limit.
fn one_per_line(all: &[Value]) -> String {
    let rows: Vec<String> = all
        .iter()
        .map(|v| format!("  {}", serde_json::to_string(v).expect("json")))
        .collect();
    format!("[\n{}\n]\n", rows.join(",\n"))
}
