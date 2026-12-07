//! On-chain checks of the queued EVM APIs against contracts we wrote
//! (`packages/contracts/evm/fixtures/contracts`), on a local anvil chain:
//!
//! - `evm.logs.export` reads the logs of `LogsEmitter` and must give back exactly
//!   what was sent;
//! - `evm.merkle.distribution` makes the root and the proofs that `MerkleClaim`
//!   (a MerkleDistributor-style contract) accepts: a valid proof claims, a bad
//!   proof, a wrong amount and a second claim all revert.
//!
//! The tests are skipped, with a message, when `anvil` (Foundry) is not installed:
//! `curl -L https://foundry.paradigm.xyz | bash && foundryup`, or set `ANVIL_BIN`.
//! Set `SNAPFZZ_RECORD_VECTORS=1` to rewrite `vectors/evm.logs.export.v1.json` from
//! the node answers of the run. The gate replays that file offline.
//!
//! Run: `cargo test -p snapfzz-evm-core --test jobs_onchain -- --nocapture`

use alloy_dyn_abi::DynSolValue;
use alloy_primitives::{Address, U256, hex, keccak256};
use futures::future::LocalBoxFuture;
use serde_json::{Value, json};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Ctx, MemIo, Rpc};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

fn anvil_bin() -> String {
    std::env::var("ANVIL_BIN").unwrap_or_else(|_| "anvil".into())
}

struct Anvil {
    child: Child,
    port: u16,
}

impl Drop for Anvil {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn http_post(port: u16, body: &str) -> Result<String, String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(20))).ok();
    let req = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let (head, rest) = text.split_once("\r\n\r\n").ok_or("no response head")?;
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut out = String::new();
        let mut rest = rest;
        while let Some((len, tail)) = rest.split_once("\r\n") {
            let n = usize::from_str_radix(len.trim(), 16).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            out.push_str(&tail[..n]);
            rest = &tail[n + 2..];
        }
        return Ok(out);
    }
    Ok(rest.to_string())
}

/// JSON-RPC to the node. `Err` carries the node's error message.
fn rpc(port: u16, method: &str, params: Value) -> Result<Value, String> {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let v: Value = serde_json::from_str(&http_post(port, &body)?).map_err(|e| e.to_string())?;
    match v.get("error") {
        Some(e) => Err(e
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error")
            .to_string()),
        None => Ok(v["result"].clone()),
    }
}

/// Start anvil, or `None` (with a message) when it is not installed.
fn start_anvil() -> Option<Anvil> {
    let port = TcpListener::bind("127.0.0.1:0")
        .ok()?
        .local_addr()
        .ok()?
        .port();
    let child = match Command::new(anvil_bin())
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
    {
        Ok(c) => c,
        Err(_) => {
            eprintln!(
                "SKIPPED: anvil is not installed. Install Foundry (curl -L https://foundry.paradigm.xyz | bash; foundryup) or set ANVIL_BIN to run the on-chain tests."
            );
            return None;
        }
    };
    let node = Anvil { child, port };
    let until = Instant::now() + Duration::from_secs(15);
    while Instant::now() < until {
        if rpc(port, "eth_chainId", json!([])).is_ok() {
            return Some(node);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("anvil did not answer on port {port}");
}

struct Artifact {
    bytecode: Vec<u8>,
}

fn artifact(name: &str) -> Artifact {
    let path = format!(
        "{}/../../contracts/evm/fixtures/artifacts/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("artifact")).unwrap();
    Artifact {
        bytecode: hex::decode(v["bytecode"].as_str().unwrap()).unwrap(),
    }
}

fn selector(sig: &str) -> Vec<u8> {
    keccak256(sig.as_bytes())[..4].to_vec()
}

fn addr_of(v: &Value) -> Address {
    v.as_str().unwrap().parse().unwrap()
}

struct Chain {
    node: Anvil,
    accounts: Vec<Address>,
}

impl Chain {
    fn new(node: Anvil) -> Chain {
        let accounts = rpc(node.port, "eth_accounts", json!([]))
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(addr_of)
            .collect();
        Chain { node, accounts }
    }

    fn send(&self, from: Address, to: Option<Address>, data: Vec<u8>) -> Result<Value, String> {
        let mut tx = json!({ "from": from.to_string(), "data": format!("0x{}", hex::encode(data)), "gas": "0x1e8480" });
        if let Some(t) = to {
            tx["to"] = json!(t.to_string());
        }
        let hash = rpc(self.node.port, "eth_sendTransaction", json!([tx]))?;
        let until = Instant::now() + Duration::from_secs(10);
        let receipt = loop {
            let r = rpc(self.node.port, "eth_getTransactionReceipt", json!([hash]))?;
            if !r.is_null() || Instant::now() > until {
                break r;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        if receipt.is_null() {
            return Err("no receipt".into());
        }
        if receipt["status"] == "0x0" {
            return Err("transaction reverted".into());
        }
        Ok(receipt)
    }

    fn deploy(&self, name: &str, args: Vec<u8>) -> Address {
        let mut code = artifact(name).bytecode;
        code.extend(args);
        let r = self.send(self.accounts[0], None, code).expect("deploy");
        addr_of(&r["contractAddress"])
    }

    fn call(&self, to: Address, data: Vec<u8>) -> Vec<u8> {
        let out = rpc(
            self.node.port,
            "eth_call",
            json!([{ "to": to.to_string(), "data": format!("0x{}", hex::encode(data)) }, "latest"]),
        )
        .unwrap();
        hex::decode(out.as_str().unwrap()).unwrap()
    }

    fn block(&self) -> u64 {
        u64::from_str_radix(
            rpc(self.node.port, "eth_blockNumber", json!([]))
                .unwrap()
                .as_str()
                .unwrap()
                .trim_start_matches("0x"),
            16,
        )
        .unwrap()
    }
}

fn params(vals: Vec<DynSolValue>) -> Vec<u8> {
    DynSolValue::Tuple(vals).abi_encode_params()
}

fn call_data(sig: &str, vals: Vec<DynSolValue>) -> Vec<u8> {
    let mut d = selector(sig);
    d.extend(params(vals));
    d
}

/// The node, called from the engine. It records every answer and can emulate a
/// provider that refuses a `getLogs` range wider than `max_span` blocks.
struct NodeRpc {
    port: u16,
    max_span: Option<u64>,
    log: Rc<RefCell<Vec<Value>>>,
}

impl Rpc for NodeRpc {
    fn call(
        &self,
        network: String,
        method: String,
        p: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let refused = (method == "eth_getLogs")
            .then(|| {
                let f = &p[0];
                let n = |k: &str| {
                    u64::from_str_radix(f[k].as_str().unwrap().trim_start_matches("0x"), 16)
                        .unwrap()
                };
                self.max_span
                    .filter(|m| n("toBlock") - n("fromBlock") + 1 > *m)
            })
            .flatten();
        let answer = match refused {
            Some(m) => Err(format!("query exceeds max block range {m}")),
            None => rpc(self.port, &method, p.clone()),
        };
        let entry = match &answer {
            Ok(r) => json!({ "network": network, "method": method, "params": p, "result": r }),
            Err(e) => {
                json!({ "network": network, "method": method, "params": p, "error": { "code": -32602, "message": e } })
            }
        };
        self.log.borrow_mut().push(entry);
        let out = answer.map_err(|e| ApiError::upstream(format!("{network} {method}: {e}")));
        Box::pin(async move { out })
    }
}

fn run_job(api: &str, input: Value, ctx: Ctx) -> (Result<Value, ApiError>, MemIo) {
    let engine = snapfzz_evm_core::engine();
    let io = MemIo::new();
    let api = engine.get(api, 1).expect("api");
    let out = futures::executor::block_on(api.job_run(input, ctx, Rc::new(io.clone())));
    (out, io)
}

fn lines(io: &MemIo) -> Vec<Value> {
    String::from_utf8(io.file().expect("result file").bytes)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn logs_export_returns_exactly_what_the_contract_emitted() {
    let Some(node) = start_anvil() else { return };
    let chain = Chain::new(node);
    let from_block = chain.block() + 1;
    let a = chain.deploy("LogsEmitter", vec![]);
    let b = chain.deploy("LogsEmitter", vec![]);
    let sender = |i: usize| chain.accounts[i % 3];
    let mut sent: Vec<(u64, Address, Address, u64)> = Vec::new(); // (block, from, to, value) on `a`
    for i in 0..7u64 {
        let to = chain.accounts[3 + (i as usize % 4)];
        let from = sender(i as usize);
        let r = chain
            .send(
                from,
                Some(a),
                call_data(
                    "transfer(address,uint256)",
                    vec![
                        DynSolValue::Address(to),
                        DynSolValue::Uint(U256::from(1000 + i * 17), 256),
                    ],
                ),
            )
            .unwrap();
        sent.push((
            u64::from_str_radix(
                r["blockNumber"].as_str().unwrap().trim_start_matches("0x"),
                16,
            )
            .unwrap(),
            from,
            to,
            1000 + i * 17,
        ));
        // Other events and another contract in between must not leak into the export.
        chain
            .send(
                from,
                Some(a),
                call_data(
                    "note(uint256,string,bytes32,bool)",
                    vec![
                        DynSolValue::Uint(U256::from(i), 256),
                        DynSolValue::String(format!("note, \"{i}\"")),
                        DynSolValue::FixedBytes([i as u8 + 1; 32].into(), 32),
                        DynSolValue::Bool(i % 2 == 0),
                    ],
                ),
            )
            .unwrap();
        chain
            .send(
                from,
                Some(b),
                call_data(
                    "transfer(address,uint256)",
                    vec![
                        DynSolValue::Address(to),
                        DynSolValue::Uint(U256::from(7), 256),
                    ],
                ),
            )
            .unwrap();
    }
    chain
        .send(
            chain.accounts[1],
            Some(a),
            call_data(
                "batch(uint256[])",
                vec![DynSolValue::Array(vec![
                    DynSolValue::Uint(U256::from(5), 256),
                    DynSolValue::Uint(U256::from(6), 256),
                    DynSolValue::Uint(U256::from(u64::MAX), 256),
                ])],
            ),
        )
        .unwrap();
    let to_block = chain.block();
    let record = std::env::var("SNAPFZZ_RECORD_VECTORS").is_ok();
    let mut vectors: Vec<Value> = Vec::new();
    let source = "Recorded from a local anvil chain (chain id 31337, shown as evm:1): LogsEmitter.sol deployed and called by the test, with the node answers unchanged. The test checks the decoded dataset against what it sent.";

    let mut export = |name: &str, max_span: Option<u64>, input: Value| -> (Value, MemIo) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let ctx = Ctx::new(
            "req_onchain",
            Rc::new(NodeRpc {
                port: chain.node.port,
                max_span,
                log: log.clone(),
            }),
        );
        let (out, io) = run_job("evm.logs.export", input.clone(), ctx);
        let out = out.unwrap_or_else(|e| panic!("{name}: {} {}", e.code(), e.message));
        let file = io.file().unwrap();
        let text = String::from_utf8(file.bytes).unwrap();
        let dataset = if text.starts_with('{') {
            Value::Array(
                text.lines()
                    .map(|l| serde_json::from_str(l).unwrap())
                    .collect(),
            )
        } else {
            Value::String(text)
        };
        vectors.push(json!({ "name": name, "source": source, "input": input, "rpc": *log.borrow(), "output": out, "dataset": dataset }));
        (out, io)
    };

    // 1. Transfer of contract `a`, in chunks of 3 blocks, as NDJSON.
    let (out, io) = export(
        "transfers-of-one-contract-ndjson",
        None,
        json!({
            "network": "evm:1",
            "addresses": [a.to_string()],
            "event": "Transfer(address indexed from, address indexed to, uint256 value)",
            "from_block": from_block, "to_block": to_block, "format": "ndjson", "chunk_blocks": 3
        }),
    );
    let rows = lines(&io);
    assert_eq!(out["logs"], 7);
    assert_eq!(out["event_signature"], "Transfer(address,address,uint256)");
    assert_eq!(
        out["topic0"],
        format!(
            "0x{}",
            hex::encode(keccak256(b"Transfer(address,address,uint256)"))
        )
    );
    assert!(
        out["requests"].as_u64().unwrap() > 3,
        "the range was read in chunks"
    );
    assert_eq!(rows.len(), 7);
    for (row, (block, from, to, value)) in rows.iter().zip(&sent) {
        assert_eq!(row["block_number"], *block);
        assert_eq!(row["address"], a.to_checksum(None));
        assert_eq!(row["from"], from.to_checksum(None));
        assert_eq!(row["to"], to.to_checksum(None));
        assert_eq!(row["value"], value.to_string());
    }
    let seen: Vec<u64> = rows
        .iter()
        .map(|r| r["log_index"].as_u64().unwrap())
        .collect();
    assert!(seen.iter().all(|i| *i == 0), "one log per transaction");

    // 2. Both contracts at once, as CSV.
    let (out, io) = export(
        "transfers-of-two-contracts-csv",
        None,
        json!({
            "network": "evm:1",
            "addresses": [a.to_string(), b.to_string()],
            "event": "event Transfer(address indexed from, address indexed to, uint256 value)",
            "from_block": from_block, "to_block": to_block
        }),
    );
    assert_eq!(out["logs"], 14);
    let csv = String::from_utf8(io.file().unwrap().bytes).unwrap();
    assert_eq!(
        csv.lines().next().unwrap(),
        "block_number,block_hash,tx_hash,tx_index,log_index,address,from,to,value"
    );
    assert_eq!(csv.lines().count(), 15);

    // 3. A node that refuses ranges wider than 4 blocks: the export halves the chunk and still gets everything.
    let (out, _) = export(
        "provider-limit-halves-the-chunk",
        Some(4),
        json!({
            "network": "evm:1",
            "addresses": [a.to_string()],
            "event": "Transfer(address indexed from, address indexed to, uint256 value)",
            "from_block": from_block, "to_block": from_block + 9, "format": "ndjson", "chunk_blocks": 10
        }),
    );
    assert!(out["requests"].as_u64().unwrap() >= 4);

    // 4. Non-indexed string, bytes32 and bool, with CSV quoting, and `to_block` left out (latest).
    let (out, io) = export(
        "note-with-string-bytes32-bool-latest-block",
        None,
        json!({
            "network": "evm:1",
            "addresses": [a.to_string()],
            "event": "Note(uint256 indexed id, string text, bytes32 tag, bool flag)",
            "from_block": from_block, "chunk_blocks": 50
        }),
    );
    assert_eq!(out["to_block"], to_block);
    assert_eq!(out["logs"], 7);
    let csv = String::from_utf8(io.file().unwrap().bytes).unwrap();
    let second = csv.lines().nth(2).unwrap();
    assert!(second.contains("\"note, \"\"1\"\"\""), "{second}");
    assert!(
        second.ends_with(&format!("0x{},false", "02".repeat(32))),
        "{second}"
    );

    // 5. An array parameter.
    let (out, io) = export(
        "batch-with-an-array",
        None,
        json!({
            "network": "evm:1",
            "addresses": [a.to_string()],
            "event": "Batch(address indexed sender, uint256[] amounts)",
            "from_block": from_block, "to_block": to_block, "format": "ndjson"
        }),
    );
    assert_eq!(out["logs"], 1);
    assert_eq!(
        lines(&io)[0]["amounts"],
        json!(["5", "6", u64::MAX.to_string()])
    );

    // 6. A range with no logs is an empty dataset, not an error.
    let (out, io) = export(
        "no-logs-in-range",
        None,
        json!({
            "network": "evm:1",
            "addresses": [a.to_string()],
            "event": "Transfer(address indexed from, address indexed to, uint256 value)",
            "from_block": 0, "to_block": from_block - 1
        }),
    );
    assert_eq!(out["logs"], 0);
    assert_eq!(
        String::from_utf8(io.file().unwrap().bytes)
            .unwrap()
            .lines()
            .count(),
        1
    );

    for (name, input, code) in [
        (
            "end-before-start",
            json!({ "network": "evm:1", "addresses": [a.to_string()], "event": "Transfer(address indexed from, address indexed to, uint256 value)", "from_block": 10, "to_block": 5 }),
            "evm.range_too_large",
        ),
        (
            "range-over-5-million-blocks",
            json!({ "network": "evm:1", "addresses": [a.to_string()], "event": "Transfer(address indexed from, address indexed to, uint256 value)", "from_block": 0, "to_block": 5_000_000 }),
            "evm.range_too_large",
        ),
        (
            "event-is-not-parseable",
            json!({ "network": "evm:1", "addresses": [a.to_string()], "event": "Transfer(", "from_block": 1, "to_block": 2 }),
            "evm.invalid_event",
        ),
        (
            "anonymous-event",
            json!({ "network": "evm:1", "addresses": [a.to_string()], "event": "Quiet(uint256 indexed id) anonymous", "from_block": 1, "to_block": 2 }),
            "evm.invalid_event",
        ),
        (
            "repeated-parameter-name",
            json!({ "network": "evm:1", "addresses": [a.to_string()], "event": "Pair(uint256 x, uint256 x)", "from_block": 1, "to_block": 2 }),
            "evm.invalid_event",
        ),
        (
            "parameter-name-clashes-with-a-column",
            json!({ "network": "evm:1", "addresses": [a.to_string()], "event": "Pair(uint256 address)", "from_block": 1, "to_block": 2 }),
            "evm.invalid_event",
        ),
        (
            "no-addresses",
            json!({ "network": "evm:1", "addresses": [], "event": "Transfer(address indexed from, address indexed to, uint256 value)", "from_block": 1, "to_block": 2 }),
            "invalid_input",
        ),
        (
            "bad-address",
            json!({ "network": "evm:1", "addresses": ["0x12"], "event": "Transfer(address indexed from, address indexed to, uint256 value)", "from_block": 1, "to_block": 2 }),
            "evm.invalid_address",
        ),
        (
            "unsupported-network",
            json!({ "network": "evm:999999", "addresses": [a.to_string()], "event": "Transfer(address indexed from, address indexed to, uint256 value)", "from_block": 1, "to_block": 2 }),
            "invalid_input",
        ),
        (
            "zero-chunk",
            json!({ "network": "evm:1", "addresses": [a.to_string()], "event": "Transfer(address indexed from, address indexed to, uint256 value)", "from_block": 1, "to_block": 2, "chunk_blocks": 0 }),
            "invalid_input",
        ),
    ] {
        let (out, _) = run_job("evm.logs.export", input.clone(), Ctx::pure());
        assert_eq!(out.unwrap_err().code(), code, "{name}");
        vectors.push(json!({ "name": name, "source": "Rejected by the API contract before any node call", "input": input, "error": code }));
    }

    if record {
        let path = format!(
            "{}/../vectors/evm.logs.export.v1.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(
            &path,
            // One vector a line, so that the file stays short (ADR-021).
            format!(
                "[\n{}\n]\n",
                vectors
                    .iter()
                    .map(|v| serde_json::to_string(v).unwrap())
                    .collect::<Vec<_>>()
                    .join(",\n")
            ),
        )
        .unwrap();
        eprintln!("recorded {} vectors to {path}", vectors.len());
    }
}

fn is_revert(e: &str, why: &str) -> bool {
    e.contains(why) || e.contains("revert")
}

#[test]
fn merkle_proofs_are_accepted_by_our_claim_contract() {
    let Some(node) = start_anvil() else { return };
    let chain = Chain::new(node);
    // 37 recipients: an odd count, so the tree is not a full binary tree.
    let rows: Vec<(Address, U256)> = (0..37u64)
        .map(|i| {
            let a = Address::from_slice(&keccak256(format!("recipient-{i}").as_bytes())[..20]);
            (
                a,
                U256::from(10u64.pow(18)) * U256::from(i + 1) + U256::from(i * 13),
            )
        })
        .collect();
    let input = json!({ "rows": rows.iter().map(|(a, v)| json!({ "address": a.to_checksum(None), "amount": v.to_string() })).collect::<Vec<_>>() });
    let (out, io) = run_job("evm.merkle.distribution", input, Ctx::pure());
    let out = out.unwrap();
    let root: alloy_primitives::B256 = out["root"].as_str().unwrap().parse().unwrap();
    let total: U256 = rows.iter().fold(U256::ZERO, |s, (_, v)| s + *v);
    assert_eq!(out["total_amount"], total.to_string());
    let entries = lines(&io);
    assert_eq!(entries.len(), 37);

    let claim = chain.deploy("MerkleClaim", root.to_vec());
    let proof_of = |e: &Value| -> DynSolValue {
        DynSolValue::Array(
            e["proof"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| DynSolValue::FixedBytes(p.as_str().unwrap().parse().unwrap(), 32))
                .collect(),
        )
    };
    let claim_call = |account: Address, amount: U256, proof: DynSolValue| {
        call_data(
            "claim(address,uint256,bytes32[])",
            vec![
                DynSolValue::Address(account),
                DynSolValue::Uint(amount, 256),
                proof,
            ],
        )
    };
    let is_claimed = |account: Address| {
        chain.call(
            claim,
            call_data("claimed(address)", vec![DynSolValue::Address(account)]),
        )[31]
            == 1
    };
    let sender = chain.accounts[9];

    // The contract and the API agree on the leaf.
    let leaf = chain.call(
        claim,
        call_data(
            "leafOf(address,uint256)",
            vec![
                DynSolValue::Address(rows[0].0),
                DynSolValue::Uint(rows[0].1, 256),
            ],
        ),
    );
    assert_eq!(
        format!("0x{}", hex::encode(leaf)),
        entries[0]["leaf"].as_str().unwrap()
    );

    // Bad claims revert and leave the contract unchanged.
    let e0 = &entries[0];
    let mut tampered: Vec<DynSolValue> = match proof_of(e0) {
        DynSolValue::Array(v) => v,
        _ => unreachable!(),
    };
    if let DynSolValue::FixedBytes(w, _) = &mut tampered[0] {
        w.0[0] ^= 1;
    }
    let err = chain
        .send(
            sender,
            Some(claim),
            claim_call(rows[0].0, rows[0].1, DynSolValue::Array(tampered)),
        )
        .unwrap_err();
    assert!(is_revert(&err, "invalid proof"), "{err}");
    let err = chain
        .send(
            sender,
            Some(claim),
            claim_call(rows[0].0, rows[0].1 + U256::from(1), proof_of(e0)),
        )
        .unwrap_err();
    assert!(is_revert(&err, "invalid proof"), "{err}");
    let err = chain
        .send(
            sender,
            Some(claim),
            claim_call(rows[1].0, rows[1].1, proof_of(e0)),
        )
        .unwrap_err();
    assert!(is_revert(&err, "invalid proof"), "{err}");
    let err = chain
        .send(
            sender,
            Some(claim),
            claim_call(chain.accounts[0], rows[0].1, proof_of(e0)),
        )
        .unwrap_err();
    assert!(is_revert(&err, "invalid proof"), "{err}");
    assert!(!is_claimed(rows[0].0));

    // Every valid proof claims, once.
    for (i, e) in entries.iter().enumerate() {
        let r = chain
            .send(
                sender,
                Some(claim),
                claim_call(rows[i].0, rows[i].1, proof_of(e)),
            )
            .unwrap_or_else(|er| panic!("row {i}: {er}"));
        assert_eq!(r["logs"].as_array().unwrap().len(), 1, "one Claimed event");
        assert!(is_claimed(rows[i].0));
    }
    let err = chain
        .send(
            sender,
            Some(claim),
            claim_call(rows[5].0, rows[5].1, proof_of(&entries[5])),
        )
        .unwrap_err();
    assert!(is_revert(&err, "already claimed"), "{err}");
    let paid = chain.call(claim, selector("totalClaimed()").to_vec());
    assert_eq!(
        U256::from_be_slice(&paid),
        total,
        "the whole distribution was claimed, nothing more"
    );
}
