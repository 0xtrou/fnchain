//! A local anvil chain, JSON-RPC over plain HTTP, and an `Rpc` port that
//! answers from that chain while recording every call (the `rpc` list of a
//! golden vector).

use fnchain_shared_core::{ApiError, codes};
use fnchain_shared_engine::Rpc;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A tool of the Foundry toolchain on PATH, or in `FNCHAIN_FOUNDRY_BIN`.
pub fn find_tool(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(d) = std::env::var_os("FNCHAIN_FOUNDRY_BIN") {
        dirs.push(PathBuf::from(d));
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// POST a JSON-RPC request to `http://127.0.0.1:<port>` and return the parsed body.
fn post(port: u16, body: &str) -> Result<Value, String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(30))).ok();
    let req = format!(
        "POST / HTTP/1.0\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw);
    let (_, payload) = text.split_once("\r\n\r\n").ok_or("no HTTP body")?;
    serde_json::from_str(payload).map_err(|e| format!("{e}: {payload}"))
}

pub struct Chain {
    pub port: u16,
    child: Child,
}

impl Drop for Chain {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Chain {
    /// Start anvil as chain id 1 with fixed gas prices, so recorded answers are stable.
    pub fn start(anvil: &Path) -> Chain {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .expect("a free port");
        let child = Command::new(anvil)
            .args(["--port", &port.to_string(), "--chain-id", "1", "--silent"])
            .args(["--base-fee", "1000000000", "--gas-price", "2000000000"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start anvil");
        let chain = Chain { port, child };
        let t = Instant::now();
        while chain.call("eth_chainId", json!([])).is_err() {
            assert!(t.elapsed() < Duration::from_secs(20), "anvil did not start");
            std::thread::sleep(Duration::from_millis(100));
        }
        chain
    }

    /// One JSON-RPC call: the result, or the error object's message.
    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let v = post(self.port, &body.to_string())?;
        match v.get("error") {
            Some(e) => Err(e
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_string()),
            None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
        }
    }

    pub fn ok(&self, method: &str, params: Value) -> Value {
        self.call(method, params)
            .unwrap_or_else(|e| panic!("{method} failed: {e}"))
    }

    pub fn set_code(&self, address: &str, code: &str) {
        self.ok("anvil_setCode", json!([address, code]));
    }

    /// Send a transaction from an unlocked dev account and check it succeeded.
    pub fn send(&self, from: &str, to: &str, data: &str) {
        let hash = self.ok(
            "eth_sendTransaction",
            json!([{ "from": from, "to": to, "data": data, "gas": "0x100000" }]),
        );
        let t = Instant::now();
        let receipt = loop {
            let r = self.ok("eth_getTransactionReceipt", json!([hash]));
            if !r.is_null() {
                break r;
            }
            assert!(
                t.elapsed() < Duration::from_secs(20),
                "transaction was not mined"
            );
            std::thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(receipt["status"], "0x1", "transaction to {to} reverted");
    }
}

/// The `Rpc` port for a test: answers from the chain, answers `bundler:*`
/// with a canned ERC-4337 bundler reply, and records every call.
pub struct LiveRpc {
    pub chain: Rc<Chain>,
    pub log: Rc<RefCell<Vec<Value>>>,
}

impl LiveRpc {
    pub fn new(chain: &Rc<Chain>) -> (Rc<LiveRpc>, Rc<RefCell<Vec<Value>>>) {
        let log = Rc::new(RefCell::new(Vec::new()));
        (
            Rc::new(LiveRpc {
                chain: chain.clone(),
                log: log.clone(),
            }),
            log,
        )
    }
}

/// What the stand-in bundler answers to `eth_estimateUserOperationGas`.
/// Paymaster limits are present only when the operation has a paymaster.
fn bundler_reply(params: &Value) -> Value {
    let op = &params[0];
    let mut r = json!({
        "preVerificationGas": "0xb2f0",
        "verificationGasLimit": "0x186a0",
        "callGasLimit": "0x7a120"
    });
    if op.get("paymaster").is_some() {
        r["paymasterVerificationGasLimit"] = json!("0x7d00");
        r["paymasterPostOpGasLimit"] = json!("0x4e20");
    }
    r
}

impl Rpc for LiveRpc {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> futures::future::LocalBoxFuture<'static, Result<Value, ApiError>> {
        let outcome = if network.starts_with("bundler:") {
            Ok(bundler_reply(&params))
        } else {
            self.chain.call(&method, params.clone())
        };
        let mut entry = json!({ "network": network, "method": method, "params": params });
        let result = match outcome {
            Ok(v) => {
                entry["result"] = v.clone();
                Ok(v)
            }
            Err(msg) => {
                entry["error"] = json!(msg);
                Err(ApiError::new(
                    &codes::UPSTREAM_UNAVAILABLE,
                    format!("{network} {method}: {msg}"),
                ))
            }
        };
        self.log.borrow_mut().push(entry);
        Box::pin(async move { result })
    }
}
