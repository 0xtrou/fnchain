//! Turns the public RPC directory (`packages/catalog/rpc`, DEC-064) into the compact JSON the resolver
//! embeds: only the JSON-RPC kinds, only the flags that are on, no comments. The resolver reads it
//! with `include_str!`, so the Worker carries a few kilobytes, not the pretty-printed files.

use serde_json::{Map, Value, json};
use std::{env, fs, path::Path};

/// Kinds the JSON-RPC port can talk to. Sui GraphQL and Esplora REST have other shapes.
const JSON_RPC_KINDS: [&str; 4] = ["evm", "solana", "ton", "bitcoin-rpc"];
const FILES: [&str; 5] = ["evm", "solana", "sui", "ton", "bitcoin"];

fn read(dir: &Path, name: &str) -> Value {
    let path = dir.join(name);
    println!("cargo:rerun-if-changed={}", path.display());
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Flags that are on, as `cap: n` (`true` is 1, a range is its block count).
fn caps(supports: &Value) -> Value {
    let mut out = Map::new();
    if let Some(map) = supports.as_object() {
        for (cap, v) in map {
            let n = match v {
                Value::Bool(true) => 1,
                Value::Number(n) => n.as_u64().unwrap_or(0),
                _ => 0,
            };
            if n > 0 {
                out.insert(cap.clone(), json!(n));
            }
        }
    }
    Value::Object(out)
}

fn endpoints(group: &Value, kind: &str, into: &mut Map<String, Value>) {
    let Some(network) = group["network"].as_str() else {
        return;
    };
    let list = into
        .entry(network.to_string())
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .expect("array");
    for e in group["endpoints"].as_array().into_iter().flatten() {
        if let Some(url) = e["url"].as_str() {
            list.push(json!({ "k": kind, "u": url, "s": caps(&e["supports"]) }));
        }
    }
}

fn main() {
    let dir =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("manifest dir")).join("../../catalog/rpc");
    let methods = read(&dir, "methods.json");
    let mut method_caps = Map::new();
    for kind in JSON_RPC_KINDS {
        method_caps.insert(kind.to_string(), methods["kinds"][kind]["methods"].clone());
    }
    let mut networks = Map::new();
    for file in FILES {
        let doc = read(&dir, &format!("{file}.json"));
        if file == "evm" {
            for group in doc["networks"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
            {
                endpoints(group, "evm", &mut networks);
            }
        } else {
            for group in doc["networks"].as_array().into_iter().flatten() {
                match group["kind"].as_str() {
                    Some(kind) if JSON_RPC_KINDS.contains(&kind) => {
                        endpoints(group, kind, &mut networks)
                    }
                    _ => {}
                }
            }
        }
    }
    let out = json!({ "m": method_caps, "n": networks });
    let target = Path::new(&env::var("OUT_DIR").expect("out dir")).join("rpc_directory.json");
    fs::write(target, out.to_string()).expect("write rpc_directory.json");
    println!("cargo:rerun-if-changed=build.rs");
}
