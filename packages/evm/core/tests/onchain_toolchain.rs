//! On-chain checks for the container EVM APIs, on contracts we wrote
//! (`packages/contracts/evm/fixtures/contracts`): compile them with the pinned compilers,
//! deploy them on a local anvil chain, and run `evm.source.compile`, `evm.source.verify`,
//! `evm.bytecode.decompile` and `evm.storage.diff` against what is on that chain.
//!
//! It needs two things that CI and a bare checkout may not have, and prints a
//! `SKIPPED` line instead of failing when one is missing:
//! - `anvil` (Foundry) on PATH;
//! - the pinned compilers: `cargo run -p snapfzz-evm-toolchain -- install <dir>`,
//!   then `COMPILERS_DIR=<dir>` (default `/opt/compilers`, where the image has them).
//!
//! The compilers run through the same `snapfzz-evm-toolchain` code the container
//! runs, so no Docker is needed. `docker_image_answers_like_native` additionally
//! builds the image and runs it, and is skipped when Docker is not available.
//!
//! Run: `cargo test -p snapfzz-evm-core --test onchain_toolchain -- --nocapture`
//! Re-record the golden vectors from the live run:
//! `SNAPFZZ_RECORD_VECTORS=1 cargo test -p snapfzz-evm-core --test onchain_toolchain -- --nocapture`
//! Without the variable the live results must equal the committed vectors.

use futures::future::LocalBoxFuture;
use serde_json::{Value, json};
use snapfzz_evm_core::engine;
use snapfzz_evm_toolchain::run::compile as run_compiler;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Ctx, Rpc, Tools};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn contract(name: &str) -> String {
    let p = repo()
        .join("packages/contracts/evm/fixtures/contracts")
        .join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn compilers_dir() -> PathBuf {
    PathBuf::from(std::env::var("COMPILERS_DIR").unwrap_or_else(|_| "/opt/compilers".into()))
}

fn have(cmd: &str) -> bool {
    Command::new(cmd)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// `None` and a printed reason when this machine cannot run the live checks.
fn prerequisites() -> Option<PathBuf> {
    if !have("anvil") {
        eprintln!(
            "SKIPPED: anvil is not installed. Install Foundry (https://getfoundry.sh: `foundryup`, or `npm i @foundry-rs/anvil`) and run again."
        );
        return None;
    }
    let dir = compilers_dir();
    if !dir.join("solidity-0.8.28").is_file() {
        eprintln!(
            "SKIPPED: no pinned compilers in {}. Run `cargo run -p snapfzz-evm-toolchain -- install <dir>` and set COMPILERS_DIR=<dir>.",
            dir.display()
        );
        return None;
    }
    Some(dir)
}

/// Runs the compilers on this machine, with the container's own code, and records every call.
struct NativeTools {
    dir: PathBuf,
    log: RefCell<Vec<Value>>,
}

impl Tools for NativeTools {
    fn call(&self, tool: String, input: Value) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let language = input["language"].as_str().unwrap_or("").to_string();
        let version = input["version"].as_str().unwrap_or("").to_string();
        let limit = Duration::from_secs(60);
        let answer = run_compiler(
            &self.dir,
            &language,
            &version,
            &input["standard_json"],
            limit,
        )
        .to_json(limit);
        self.log
            .borrow_mut()
            .push(json!({ "tool": tool, "input": input, "output": answer.clone() }));
        Box::pin(async move { Ok(answer) })
    }
}

struct Anvil {
    child: Child,
    url: String,
}

impl Anvil {
    fn start() -> Anvil {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .expect("a free port");
        let child = Command::new("anvil")
            .args([
                "--port",
                &port.to_string(),
                "--silent",
                "--chain-id",
                "31337",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start anvil");
        let a = Anvil {
            child,
            url: format!("http://127.0.0.1:{port}"),
        };
        for _ in 0..100 {
            if a.rpc("eth_chainId", json!([])).is_ok() {
                return a;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("anvil did not start");
    }

    fn rpc(&self, method: &str, params: Value) -> Result<Value, String> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let v: Value = ureq::post(&self.url)
            .send_json(body)
            .map_err(|e| e.to_string())?
            .into_json()
            .map_err(|e| e.to_string())?;
        match v.get("error") {
            Some(e) => Err(e.to_string()),
            None => Ok(v["result"].clone()),
        }
    }

    /// Deploy `creation` (0x hex) from the first unlocked dev account; return the address.
    fn deploy(&self, creation: &str, constructor_args: &str) -> String {
        let from = self.rpc("eth_accounts", json!([])).unwrap()[0]
            .as_str()
            .unwrap()
            .to_string();
        let data = format!("{creation}{constructor_args}");
        let tx = self
            .rpc(
                "eth_sendTransaction",
                json!([{ "from": from, "data": data, "gas": "0x1000000" }]),
            )
            .unwrap();
        let mut receipt = Value::Null;
        for _ in 0..50 {
            receipt = self.rpc("eth_getTransactionReceipt", json!([tx])).unwrap();
            if !receipt.is_null() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(receipt["status"], "0x1", "deployment reverted: {receipt}");
        receipt["contractAddress"].as_str().unwrap().to_string()
    }

    fn code(&self, address: &str) -> String {
        self.rpc("eth_getCode", json!([address, "latest"]))
            .unwrap()
            .as_str()
            .unwrap()
            .to_string()
    }
}

impl Drop for Anvil {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Forwards node calls to anvil whatever the network name, and records them.
struct AnvilRpc {
    url: String,
    log: RefCell<Vec<Value>>,
}

impl Rpc for AnvilRpc {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let v: Value = ureq::post(&self.url)
            .send_json(body)
            .unwrap()
            .into_json()
            .unwrap();
        let result = v["result"].clone();
        self.log.borrow_mut().push(
            json!({ "network": network, "method": method, "params": params, "result": result }),
        );
        Box::pin(async move { Ok(result) })
    }
}

/// One recorded call: what went in, what came out, and the tool and node answers it used.
struct Recorded {
    api: &'static str,
    vector: Value,
    result: Result<Value, ApiError>,
}

fn run(
    api: &'static str,
    name: &str,
    source: &str,
    input: Value,
    dir: &Path,
    anvil: &Anvil,
) -> Recorded {
    let tools = Rc::new(NativeTools {
        dir: dir.to_path_buf(),
        log: RefCell::new(Vec::new()),
    });
    let rpc = Rc::new(AnvilRpc {
        url: anvil.url.clone(),
        log: RefCell::new(Vec::new()),
    });
    let ctx = Ctx::new("req_onchain", rpc.clone()).with_tools(tools.clone());
    let result =
        futures::executor::block_on(engine().dispatch(api, 1, input.clone(), ctx)).map(|(v, _)| v);
    let mut vector = json!({ "name": name, "source": source, "input": input });
    if !tools.log.borrow().is_empty() {
        vector["tools"] = Value::Array(tools.log.borrow().clone());
    }
    if !rpc.log.borrow().is_empty() {
        vector["rpc"] = Value::Array(rpc.log.borrow().clone());
    }
    match &result {
        Ok(v) => vector["output"] = v.clone(),
        Err(e) => vector["error"] = json!(e.code()),
    }
    Recorded {
        api,
        vector,
        result,
    }
}

fn ok(r: &Recorded) -> &Value {
    match &r.result {
        Ok(v) => v,
        Err(e) => panic!(
            "{} / {}: {} {}",
            r.api,
            r.vector["name"],
            e.code(),
            e.message
        ),
    }
}

fn err_code(r: &Recorded) -> &'static str {
    match &r.result {
        Err(e) => e.code(),
        Ok(v) => panic!(
            "{} / {}: expected an error, got {v}",
            r.api, r.vector["name"]
        ),
    }
}

/// Pretty enough to review, short enough for the 1,000-line rule: the top two
/// levels are indented, anything deeper stays on one line.
fn render(v: &Value, depth: usize, out: &mut String) {
    let pad = |n: usize| "  ".repeat(n);
    match v {
        Value::Object(m) if depth < 3 && !m.is_empty() => {
            out.push_str("{\n");
            for (i, (k, x)) in m.iter().enumerate() {
                out.push_str(&format!("{}{}: ", pad(depth + 1), Value::String(k.clone())));
                render(x, depth + 1, out);
                out.push_str(if i + 1 < m.len() { ",\n" } else { "\n" });
            }
            out.push_str(&format!("{}}}", pad(depth)));
        }
        Value::Array(a) if depth < 2 && !a.is_empty() => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                render(x, depth + 1, out);
                out.push_str(if i + 1 < a.len() { ",\n" } else { "\n" });
            }
            out.push_str(&format!("{}]", pad(depth)));
        }
        _ => out.push_str(&v.to_string()),
    }
}

fn vector_path(api: &str) -> PathBuf {
    repo().join(format!("packages/evm/vectors/{api}.v1.json"))
}

/// Record the vectors, or check the live results against the committed ones.
fn finish(all: Vec<Recorded>) {
    let record = std::env::var("SNAPFZZ_RECORD_VECTORS").is_ok_and(|v| v == "1");
    let mut apis: Vec<&str> = all.iter().map(|r| r.api).collect();
    apis.dedup();
    apis.sort_unstable();
    apis.dedup();
    for api in apis {
        let vectors: Vec<Value> = all
            .iter()
            .filter(|r| r.api == api)
            .map(|r| r.vector.clone())
            .collect();
        let path = vector_path(api);
        if record {
            let mut text = String::new();
            render(&Value::Array(vectors), 0, &mut text);
            std::fs::write(&path, text + "\n").unwrap();
            eprintln!(
                "recorded {} vector(s) in {}",
                all.iter().filter(|r| r.api == api).count(),
                path.display()
            );
        } else {
            let committed: Vec<Value> =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            for v in &vectors {
                let same = committed.iter().find(|c| c["name"] == v["name"]);
                let same = same.unwrap_or_else(|| {
                    panic!("{api}: vector {} is not committed; re-record", v["name"])
                });
                assert_eq!(
                    same["input"], v["input"],
                    "{api} / {}: input changed; re-record",
                    v["name"]
                );
                assert_eq!(
                    same["output"], v["output"],
                    "{api} / {}: live output differs from the committed vector; re-record",
                    v["name"]
                );
                assert_eq!(same["error"], v["error"], "{api} / {}", v["name"]);
            }
        }
    }
}

fn sources(files: &[(&str, &str)]) -> Value {
    Value::Object(
        files
            .iter()
            .map(|(p, f)| ((*p).to_string(), Value::String(contract(f))))
            .collect(),
    )
}

const CAP: &str = "00000000000000000000000000000000000000000000000000000000000f4240"; // 1,000,000

fn creation(compile: &Recorded, name: &str) -> String {
    ok(compile)["contracts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no contract {name}"))["bytecode"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn container_apis_on_a_local_chain() {
    let Some(dir) = prerequisites() else { return };
    let anvil = Anvil::start();
    let mut all = Vec::new();
    let settings = json!({ "optimizer": { "enabled": true, "runs": 200 } });
    let token = |extra: &str| -> Value {
        let mut s = sources(&[("VerifyToken.sol", "VerifyToken.sol")]);
        s["VerifyToken.sol"] = Value::String(contract("VerifyToken.sol") + extra);
        s
    };

    // evm.source.compile: the token, and a source error.
    let compile_input =
        json!({ "compiler_version": "0.8.28", "sources": token(""), "settings": settings });
    let compiled = run(
        "evm.source.compile",
        "token-solc-0.8.28-optimized",
        "VerifyToken.sol (packages/evm/testdata/contracts) compiled by the pinned solc 0.8.28 in the toolchain code",
        compile_input,
        &dir,
        &anvil,
    );
    let c = &ok(&compiled)["contracts"][0];
    assert_eq!(c["name"], "VerifyToken");
    assert_eq!(
        c["method_identifiers"]["transfer(address,uint256)"],
        "a9059cbb"
    );
    assert_eq!(c["immutable_references"].as_object().unwrap().len(), 2);
    assert_eq!(c["storage_layout"]["storage"][0]["label"], "totalSupply");
    assert!(c["metadata"]["solc"] == "0.8.28", "{}", c["metadata"]);
    let broken = run(
        "evm.source.compile",
        "source-error",
        "A contract that uses an undeclared name: solc reports DeclarationError.",
        json!({ "compiler_version": "0.8.28",
        "sources": { "Broken.sol": "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.20;\ncontract Broken { function f() external { missing = 1; } }\n" } }),
        &dir,
        &anvil,
    );
    assert_eq!(err_code(&broken), "evm.compilation_failed");
    let old = run(
        "evm.source.compile",
        "old-compiler-0.5.17",
        "Contract in the old syntax compiled by solc 0.5.17, the oldest pinned version.",
        json!({ "compiler_version": "0.5.17",
        "sources": { "Old.sol": "pragma solidity ^0.5.0;\ncontract Old { uint256 public x; function set(uint256 v) public { x = v; } }\n" } }),
        &dir,
        &anvil,
    );
    assert_eq!(ok(&old)["contracts"][0]["name"], "Old");
    all.extend([compiled, broken, old]);

    // Deploy the token and verify it.
    let compile_for_deploy = run(
        "evm.source.compile",
        "deploy",
        "",
        json!({ "compiler_version": "0.8.28", "sources": token(""), "settings": settings }),
        &dir,
        &anvil,
    );
    let address = anvil.deploy(&creation(&compile_for_deploy, "VerifyToken"), CAP);
    let runtime = anvil.code(&address);
    let verify_input = |sources: Value, extra: Value| -> Value {
        let mut v = json!({ "compiler_version": "0.8.28", "sources": sources, "settings": settings,
            "contract": "VerifyToken", "network": "evm:1", "address": address });
        for (k, x) in extra.as_object().cloned().unwrap_or_default() {
            v[k] = x;
        }
        v
    };
    let exact = run(
        "evm.source.verify",
        "token-exact-match",
        "VerifyToken.sol deployed on a local anvil chain; code recorded as the answer of eth_getCode under network evm:1.",
        verify_input(token(""), json!({})),
        &dir,
        &anvil,
    );
    let v = ok(&exact);
    assert_eq!(
        (v["verified"].clone(), v["match_type"].clone()),
        (json!(true), json!("exact")),
        "{v}"
    );
    assert_eq!(v["immutables"].as_object().unwrap().len(), 2);
    let cap_hex = format!("0x{CAP}");
    assert!(
        v["immutables"]
            .as_object()
            .unwrap()
            .values()
            .any(|x| *x == cap_hex),
        "cap not found in {}",
        v["immutables"]
    );
    let dev_account = anvil.rpc("eth_accounts", json!([])).unwrap()[0]
        .as_str()
        .unwrap()
        .to_lowercase();
    assert!(
        v["immutables"]
            .as_object()
            .unwrap()
            .values()
            .any(|x| x.as_str().unwrap().ends_with(&dev_account[2..])),
        "owner not found"
    );

    let by_code = run(
        "evm.source.verify",
        "token-exact-match-by-bytecode",
        "The same runtime code sent as `bytecode` instead of read from a node.",
        json!({ "compiler_version": "0.8.28", "sources": token(""), "settings": settings,
        "contract": "VerifyToken", "bytecode": runtime }),
        &dir,
        &anvil,
    );
    assert_eq!(ok(&by_code)["match_type"], "exact");

    let comment = run(
        "evm.source.verify",
        "token-metadata-hash-only",
        "Same code with one extra comment line: the runtime code differs only in the metadata hash.",
        verify_input(
            token("// a comment that changes the metadata hash only\n"),
            json!({}),
        ),
        &dir,
        &anvil,
    );
    let v = ok(&comment);
    assert_eq!(
        (v["verified"].clone(), v["match_type"].clone()),
        (json!(true), json!("metadata_differs")),
        "{v}"
    );
    assert_ne!(
        v["compiled_metadata"]["ipfs"],
        v["onchain_metadata"]["ipfs"]
    );

    let alt = run(
        "evm.source.verify",
        "token-different-code",
        "VerifyTokenAlt.sol (mint without the cap check) against the deployed VerifyToken.",
        verify_input(
            sources(&[("VerifyToken.sol", "VerifyTokenAlt.sol")]),
            json!({}),
        ),
        &dir,
        &anvil,
    );
    let v = ok(&alt);
    assert_eq!(
        (v["verified"].clone(), v["match_type"].clone()),
        (json!(false), json!("none"))
    );
    assert!(v["first_difference"].is_u64());

    let unoptimized = run(
        "evm.source.verify",
        "token-wrong-settings",
        "The right sources with the optimizer off: different code.",
        json!({ "compiler_version": "0.8.28", "sources": token(""),
        "contract": "VerifyToken", "network": "evm:1", "address": address }),
        &dir,
        &anvil,
    );
    assert_eq!(ok(&unoptimized)["match_type"], "none");

    let eoa = run(
        "evm.source.verify",
        "no-code-at-address",
        "An address with no contract code: the dev account itself.",
        verify_input(token(""), json!({ "address": dev_account })),
        &dir,
        &anvil,
    );
    assert_eq!(err_code(&eoa), "evm.no_code_at_address");
    let missing = run(
        "evm.source.verify",
        "unknown-contract-name",
        "A contract name that is not in the sources.",
        verify_input(token(""), json!({ "contract": "Nope" })),
        &dir,
        &anvil,
    );
    assert_eq!(err_code(&missing), "evm.contract_not_found");
    all.extend([exact, by_code, comment, alt, unoptimized, eoa, missing]);

    // Vyper: compile, deploy, verify.
    let vy = json!({ "language": "vyper", "compiler_version": "0.4.3", "sources": { "VerifyCounter.vy": contract("VerifyCounter.vy") } });
    let vy_compile = run(
        "evm.source.compile",
        "vyper-0.4.3",
        "VerifyCounter.vy compiled by the pinned Vyper 0.4.3.",
        vy.clone(),
        &dir,
        &anvil,
    );
    let vy_addr = anvil.deploy(&creation(&vy_compile, "VerifyCounter"), "");
    let mut vy_verify_input = vy.clone();
    vy_verify_input["contract"] = json!("VerifyCounter");
    vy_verify_input["network"] = json!("evm:1");
    vy_verify_input["address"] = json!(vy_addr);
    let vy_verify = run(
        "evm.source.verify",
        "vyper-exact-match",
        "VerifyCounter.vy deployed on a local anvil chain.",
        vy_verify_input,
        &dir,
        &anvil,
    );
    assert_eq!(ok(&vy_verify)["match_type"], "exact", "{}", ok(&vy_verify));
    all.extend([vy_compile, vy_verify]);

    // evm.bytecode.decompile on the deployed token, with and without its ABI.
    let abi = ok(&compile_for_deploy)["contracts"][0]["abi"].clone();
    let bare = run(
        "evm.bytecode.decompile",
        "token-runtime-no-abi",
        "Runtime code of VerifyToken as read from the local chain; no ABI sent, so only standard selectors are named.",
        json!({ "bytecode": runtime }),
        &dir,
        &anvil,
    );
    let d = ok(&bare);
    let f = |sig: &str| {
        d["functions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["signature"] == sig)
            .cloned()
            .unwrap_or_else(|| panic!("no {sig} in {d}"))
    };
    assert_eq!(
        f("transfer(address,uint256)")["state_mutability"],
        "nonpayable"
    );
    assert_eq!(f("totalSupply()")["state_mutability"], "view");
    assert_eq!(f("totalSupply()")["reads"], json!(["0x0"]));
    assert_eq!(f("balanceOf(address)")["dynamic_storage_access"], true);
    assert_eq!(
        f("transfer(address,uint256)")["emits"][0],
        "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef"
    );
    assert_eq!(d["functions"].as_array().unwrap().len(), 7, "{d}");
    let with_abi = run(
        "evm.bytecode.decompile",
        "token-runtime-with-abi",
        "The same runtime code with the ABI from evm.source.compile: every selector is named, `donate()` is payable.",
        json!({ "bytecode": runtime, "abi": abi }),
        &dir,
        &anvil,
    );
    let d = ok(&with_abi);
    let donate = d["functions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["signature"] == "donate()")
        .unwrap();
    assert_eq!(
        (
            donate["state_mutability"].clone(),
            donate["name_source"].clone()
        ),
        (json!("payable"), json!("abi"))
    );
    let mint = d["functions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["signature"] == "mint(address,uint256)")
        .unwrap();
    assert_eq!(mint["writes"], json!(["0x0"]));
    assert!(
        d["pseudo_source"]
            .as_str()
            .unwrap()
            .contains("function mint(address,uint256) external")
    );
    let vy_code = anvil.code(&vy_addr);
    let vy_decompile = run(
        "evm.bytecode.decompile",
        "vyper-runtime",
        "Runtime code of the Vyper VerifyCounter (XOR-style dispatcher) as read from the local chain.",
        json!({ "bytecode": vy_code }),
        &dir,
        &anvil,
    );
    assert!(
        !ok(&vy_decompile)["functions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    all.extend([bare, with_abi, vy_decompile]);

    // evm.storage.diff on layouts compiled from our upgrade contracts.
    let layout = |file: &str| -> Value {
        let c = run(
            "evm.source.compile",
            "layout",
            "",
            json!({ "compiler_version": "0.8.28", "sources": sources(&[("Vault.sol", file)]) }),
            &dir,
            &anvil,
        );
        ok(&c)["contracts"][0]["storage_layout"].clone()
    };
    let (v1, v2, bad) = (
        layout("UpgradeV1.sol"),
        layout("UpgradeV2.sol"),
        layout("UpgradeV2Bad.sol"),
    );
    let safe = run(
        "evm.storage.diff",
        "append-only-upgrade",
        "UpgradeV1.sol to UpgradeV2.sol: storage layouts from solc 0.8.28; V2 only appends `treasury` and `lastUpdate`.",
        json!({ "old": v1, "new": v2 }),
        &dir,
        &anvil,
    );
    assert_eq!(ok(&safe)["compatible"], true, "{}", ok(&safe));
    let unsafe_ = run(
        "evm.storage.diff",
        "unsafe-upgrade",
        "UpgradeV1.sol to UpgradeV2Bad.sol: `treasury` inserted after `owner`, `deposits` retyped, `paused` removed.",
        json!({ "old": v1, "new": bad }),
        &dir,
        &anvil,
    );
    let u = ok(&unsafe_);
    assert_eq!(u["compatible"], false);
    let kinds: Vec<&str> = u["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["kind"].as_str().unwrap())
        .collect();
    for want in ["moved", "type_changed", "deleted"] {
        assert!(kinds.contains(&want), "missing {want} in {kinds:?}");
    }
    let same = run(
        "evm.storage.diff",
        "unchanged",
        "A layout compared with itself has no findings.",
        json!({ "old": v1, "new": v1 }),
        &dir,
        &anvil,
    );
    assert_eq!(ok(&same)["findings"], json!([]));
    let broken_layout = run(
        "evm.storage.diff",
        "layout-with-a-missing-type",
        "A variable whose type is not in `types`.",
        json!({
        "old": { "storage": [{ "label": "a", "slot": "0", "offset": 0, "type": "t_missing" }], "types": {} }, "new": v1 }),
        &dir,
        &anvil,
    );
    assert_eq!(err_code(&broken_layout), "evm.invalid_storage_layout");
    all.extend([safe, unsafe_, same, broken_layout]);

    finish(all);
}

#[test]
fn docker_image_answers_like_native() {
    let docker_ok = Command::new("docker")
        .arg("info")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !docker_ok {
        eprintln!(
            "SKIPPED: Docker is not available. With a running daemon this builds packages/evm/containers/toolchain/Dockerfile, starts it and compares one compile with the native result."
        );
        return;
    }
    let root = repo();
    let build = Command::new("docker")
        .args([
            "build",
            "--platform",
            "linux/amd64",
            "-f",
            "packages/evm/containers/toolchain/Dockerfile",
            "-t",
            "snapfzz-evm-toolchain:test",
            ".",
        ])
        .current_dir(&root)
        .status()
        .expect("docker build");
    assert!(build.success(), "docker build failed");
    let name = format!("snapfzz-toolchain-test-{}", std::process::id());
    let run = Command::new("docker")
        .args([
            "run",
            "-d",
            "--rm",
            "--name",
            &name,
            "-e",
            "INTERNAL_SECRET=docker-test-secret",
            "-p",
            "127.0.0.1:18080:8080",
            "snapfzz-evm-toolchain:test",
        ])
        .status()
        .expect("docker run");
    assert!(run.success());
    let stop = || {
        let _ = Command::new("docker")
            .args(["stop", &name])
            .stdout(Stdio::null())
            .status();
    };
    let source = contract("UpgradeV1.sol");
    let standard = json!({ "language": "Solidity", "sources": { "Vault.sol": { "content": source } },
        "settings": { "outputSelection": { "*": { "*": ["abi", "evm.deployedBytecode.object"] } } } });
    let body = json!({ "language": "solidity", "version": "0.8.28", "standard_json": standard });
    let mut answer = None;
    for _ in 0..50 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        let sig = snapfzz_shared_core::internal::sign(
            "docker-test-secret",
            now,
            "POST",
            "/compile",
            "",
            body.to_string().as_bytes(),
        );
        let post = ureq::post("http://127.0.0.1:18080/compile")
            .set(snapfzz_shared_core::internal::HEADER, &sig)
            .set("content-type", "application/json");
        if let Ok(r) = post.send_string(&body.to_string())
            && let Ok(v) = r.into_json::<Value>()
        {
            answer = Some(v);
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    stop();
    let answer = answer.expect("the container answered");
    assert_eq!(answer["status"], "ok");
    assert_eq!(answer["long_version"], "0.8.28+commit.7893614a");
    if let Some(dir) = prerequisites() {
        let native = run_compiler(
            &dir,
            "solidity",
            "0.8.28",
            &standard,
            Duration::from_secs(60),
        )
        .to_json(Duration::from_secs(60));
        assert_eq!(
            answer["output"], native["output"],
            "image and native compilers disagree"
        );
    }
}
