//! Cross-check `evm.vm.execute` against a local anvil chain (Foundry). Every
//! success, revert and halt vector is replayed on anvil with the same state and
//! calldata; status, gas used, logs, return data and changed storage must match.
//! The test is skipped with a message when `anvil` is not installed.
//!
//! Run: `cargo test -p snapfzz-evm-core --test vm_anvil -- --nocapture`
//! Install anvil: `curl -L https://foundry.paradigm.xyz | bash && foundryup`.

use serde_json::{Value, json};
use snapfzz_shared_engine::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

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

impl Anvil {
    fn start() -> Option<Anvil> {
        if Command::new("anvil").arg("--version").output().is_err() {
            eprintln!(
                "SKIPPED vm_anvil: `anvil` is not installed (install Foundry with foundryup to run this check)"
            );
            return None;
        }
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .ok()?
            .local_addr()
            .ok()?
            .port();
        let child = Command::new("anvil")
            .args([
                "--port",
                &port.to_string(),
                "--chain-id",
                "1",
                "--hardfork",
                "prague",
            ])
            .args([
                "--base-fee",
                "0",
                "--gas-price",
                "0",
                "--gas-limit",
                "30000000",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let a = Anvil { child, port };
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            if a.try_rpc("eth_chainId", json!([])).is_ok() {
                return Some(a);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("anvil did not start within 20 seconds");
    }

    fn try_rpc(&self, method: &str, params: Value) -> Result<Value, Value> {
        let body =
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
        let mut s =
            TcpStream::connect(("127.0.0.1", self.port)).map_err(|e| json!(e.to_string()))?;
        s.set_read_timeout(Some(Duration::from_secs(30))).ok();
        let req = format!(
            "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        s.write_all(req.as_bytes())
            .map_err(|e| json!(e.to_string()))?;
        let mut raw = String::new();
        s.read_to_string(&mut raw)
            .map_err(|e| json!(e.to_string()))?;
        let payload = raw.split("\r\n\r\n").nth(1).ok_or(json!("no body"))?;
        let v: Value = serde_json::from_str(payload.trim()).map_err(|e| json!(e.to_string()))?;
        match v.get("error") {
            Some(e) => Err(e.clone()),
            None => Ok(v["result"].clone()),
        }
    }

    fn rpc(&self, method: &str, params: Value) -> Value {
        self.try_rpc(method, params)
            .unwrap_or_else(|e| panic!("{method} failed: {e}"))
    }
}

fn hex_u(s: &Value) -> u128 {
    u128::from_str_radix(s.as_str().unwrap().trim_start_matches("0x"), 16).unwrap()
}

fn quantity(s: &str) -> String {
    let n: u128 = if let Some(h) = s.strip_prefix("0x") {
        u128::from_str_radix(h, 16).unwrap()
    } else {
        s.parse().unwrap()
    };
    format!("{n:#x}")
}

fn word_slot(s: &str) -> String {
    match s.strip_prefix("0x") {
        Some(h) => format!("0x{h:0>64}"),
        None => format!("0x{:064x}", s.parse::<u128>().unwrap()),
    }
}

fn load_state(a: &Anvil, input: &Value) {
    let to = input["to"]
        .as_str()
        .unwrap_or("0x0000000000000000000000000000000000002000");
    if input["mode"] != "create"
        && let Some(code) = input["code"].as_str()
    {
        a.rpc("anvil_setCode", json!([to, code]));
    }
    if let Some(state) = input["state"].as_object() {
        for (addr, acc) in state {
            if let Some(b) = acc["balance"].as_str() {
                a.rpc("anvil_setBalance", json!([addr, quantity(b)]));
            }
            if let Some(n) = acc["nonce"].as_str() {
                a.rpc("anvil_setNonce", json!([addr, quantity(n)]));
            }
            if let Some(c) = acc["code"].as_str() {
                a.rpc("anvil_setCode", json!([addr, c]));
            }
            for (k, v) in acc["storage"].as_object().into_iter().flatten() {
                a.rpc(
                    "anvil_setStorageAt",
                    json!([addr, word_slot(k), word_slot(v.as_str().unwrap())]),
                );
            }
        }
    }
}

fn vm_call(input: &Value) -> Value {
    futures::executor::block_on(snapfzz_evm_core::engine().dispatch(
        "evm.vm.execute",
        1,
        input.clone(),
        Ctx::pure(),
    ))
    .map(|(v, _)| v)
    .unwrap_or_else(|e| panic!("vm.execute failed: {}", e.code()))
}

/// Automine runs on its own task, so the receipt can lag the send by a moment.
fn receipt(a: &Anvil, hash: &Value) -> Value {
    for _ in 0..100 {
        let r = a.rpc("eth_getTransactionReceipt", json!([hash]));
        if !r.is_null() {
            return r;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("no receipt for {hash}");
}

fn replay(a: &Anvil, name: &str, input: &Value, out: &Value) {
    let snap = a.rpc("evm_snapshot", json!([]));
    let from = input["from"]
        .as_str()
        .unwrap_or("0x0000000000000000000000000000000000001000");
    let to = input["to"]
        .as_str()
        .unwrap_or("0x0000000000000000000000000000000000002000");
    a.rpc("anvil_impersonateAccount", json!([from]));
    a.rpc("anvil_setNonce", json!([from, "0x0"]));
    a.rpc("anvil_setBalance", json!([from, "0x0"]));
    load_state(a, input);
    let create = input["mode"] == "create";
    let mut data = input["calldata"].as_str().unwrap_or("0x").to_string();
    if create {
        data = format!(
            "{}{}",
            input["code"].as_str().unwrap(),
            data.trim_start_matches("0x")
        );
    }
    let gas = quantity(input["gas_limit"].as_str().unwrap_or("30000000"));
    let value = quantity(input["value"].as_str().unwrap_or("0"));
    let mut tx = json!({"from": from, "data": data, "gas": gas, "value": value, "gasPrice": "0x0"});
    if !create {
        tx["to"] = json!(to);
    }

    // Return data: eth_call with the same block fields.
    if !create && out["status"] == "success" {
        let mut over = json!({});
        if let Some(b) = input["block"].as_object() {
            if let Some(n) = b.get("number") {
                over["number"] = json!(quantity(n.as_str().unwrap()));
            }
            if let Some(t) = b.get("timestamp") {
                over["time"] = json!(quantity(t.as_str().unwrap()));
            }
            if let Some(c) = b.get("coinbase") {
                over["feeRecipient"] = c.clone();
            }
            if let Some(p) = b.get("prevrandao") {
                over["prevRandao"] = p.clone();
            }
        }
        let mut call = tx.clone();
        call["data"] = json!(data);
        let got = a.rpc("eth_call", json!([call, "latest", {}, over]));
        assert_eq!(got, out["output"], "{name}: return data differs from anvil");
    }

    // Blocks with custom fields cannot be mined on anvil with the same values,
    // so the receipt comparison covers the cases that use the default block.
    if input.get("block").is_none() {
        let hash = a.rpc("eth_sendTransaction", json!([tx]));
        let r = receipt(a, &hash);
        let want_ok = out["status"] == "success";
        assert_eq!(r["status"] == "0x1", want_ok, "{name}: status differs");
        assert_eq!(
            hex_u(&r["gasUsed"]).to_string(),
            out["gas_used"],
            "{name}: gas used differs from anvil"
        );
        let logs = r["logs"].as_array().unwrap();
        let want_logs = out["logs"].as_array().unwrap();
        assert_eq!(logs.len(), want_logs.len(), "{name}: log count");
        for (g, w) in logs.iter().zip(want_logs) {
            assert_eq!(g["address"], w["address"], "{name}: log address");
            assert_eq!(g["topics"], w["topics"], "{name}: log topics");
            assert_eq!(g["data"], w["data"], "{name}: log data");
        }
        if want_ok {
            for ch in out["state_changes"].as_array().unwrap() {
                let addr = ch["address"].as_str().unwrap();
                for s in ch["storage"].as_array().unwrap() {
                    let got = a.rpc("eth_getStorageAt", json!([addr, s["slot"], "latest"]));
                    assert_eq!(got, s["after"], "{name}: storage {addr} {}", s["slot"]);
                }
                if let Some(c) = ch["code_after"].as_str() {
                    assert_eq!(
                        a.rpc("eth_getCode", json!([addr, "latest"])),
                        c,
                        "{name}: code"
                    );
                }
                if let Some(b) = ch["balance_after"].as_str() {
                    assert_eq!(
                        hex_u(&a.rpc("eth_getBalance", json!([addr, "latest"]))).to_string(),
                        b,
                        "{name}: balance {addr}"
                    );
                }
            }
        }
        if create && want_ok {
            assert_eq!(
                r["contractAddress"], out["created_address"],
                "{name}: created address"
            );
        }
    }
    a.rpc("evm_revert", json!([snap]));
}

#[test]
fn vectors_match_anvil() {
    let Some(a) = Anvil::start() else { return };
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../vectors/evm.vm.execute.v1.json"
    );
    let vectors: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut checked = 0;
    for v in &vectors {
        let Some(out) = v.get("output") else { continue };
        if v["input"]["hardfork"]
            .as_str()
            .is_some_and(|h| h != "prague")
        {
            continue; // anvil runs one hardfork
        }
        replay(&a, v["name"].as_str().unwrap(), &v["input"], out);
        checked += 1;
    }
    assert!(checked >= 15, "only {checked} vectors were replayed");
    eprintln!("vm_anvil: {checked} vectors match anvil");
}

/// Inputs the vectors do not cover: a larger deployment run twice and a call
/// with a nonce set on the caller.
#[test]
fn deployed_contract_state_matches_anvil() {
    let Some(a) = Anvil::start() else { return };
    let art: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contracts/evm/fixtures/contracts/VmCounter.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let creation = art["creation"].as_str().unwrap();
    let creation = if creation.starts_with("0x") {
        creation.to_string()
    } else {
        format!("0x{creation}")
    };
    let from = "0x000000000000000000000000000000000000a11c";
    let input = json!({
        "mode": "create", "code": creation, "from": from,
        "calldata": format!("0x{:064x}", 3), "state": {from: {"nonce": "5"}}
    });
    let out = vm_call(&input);
    assert_eq!(out["success"], true);
    replay(&a, "nonce-5-deploy", &input, &out);
}
