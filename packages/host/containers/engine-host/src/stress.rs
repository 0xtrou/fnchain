//! Vectors near the documented input limits, for `bench`. The golden vectors are small on
//! purpose; what decides whether an API fits a Worker is the biggest input a client may send.
//! Each case is a vector (`input`, optional `uploads`), run by the same code as the golden ones.

use fnchain_shared_engine::Engine;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn first_input(engine: &Engine, tag: &str) -> Value {
    engine
        .apis()
        .find(|a| a.tag() == tag)
        .and_then(|a| a.examples().into_iter().find(|v| v.get("output").is_some()))
        .and_then(|v| v.get("input").cloned())
        .unwrap_or(Value::Null)
}

/// Solidity names declared in `src`.
fn declared(src: &str) -> BTreeSet<String> {
    let words: Vec<&str> = src
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    words
        .windows(2)
        .filter(|w| matches!(w[0], "contract" | "interface" | "library"))
        .map(|w| w[1].to_string())
        .collect()
}

/// `src` repeated `copies` times with every declared name suffixed by the copy number.
fn scale_source(src: &str, copies: usize) -> String {
    let names = declared(src);
    let mut out = String::new();
    for k in 0..copies {
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if names.contains(word.as_str()) {
                out.push_str(&format!("{word}{k}"));
            } else {
                out.push_str(word);
            }
            word.clear();
        };
        for c in src.chars() {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
            } else {
                flush(&mut word, &mut out);
                out.push(c);
            }
        }
        flush(&mut word, &mut out);
        out.push('\n');
    }
    out
}

fn scale_abi(abi: &Value, copies: usize) -> Value {
    let items = abi.as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for k in 0..copies {
        for item in &items {
            let mut item = item.clone();
            if let Some(n) = item.get("name").and_then(Value::as_str).map(str::to_owned)
                && item["type"] != "constructor"
            {
                item["name"] = json!(format!("{n}{k}"));
            }
            out.push(item);
        }
    }
    Value::Array(out)
}

fn scale_layout(layout: &Value, copies: usize) -> Value {
    let mut out = layout.clone();
    let mut storage = Vec::new();
    for k in 0..copies {
        for entry in layout["storage"].as_array().into_iter().flatten() {
            let mut e = entry.clone();
            let slot: u64 = e["slot"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
            e["slot"] = json!((slot + 10 * k as u64).to_string());
            e["label"] = json!(format!("{}{k}", e["label"].as_str().unwrap_or("v")));
            storage.push(e);
        }
    }
    out["storage"] = Value::Array(storage);
    out
}

fn csv(rows: usize) -> String {
    let mut text = String::from("address,amount\n");
    for i in 0..rows {
        text.push_str(&format!("0x{:040x},{}\n", i as u128 * 7919 + 1, 1000 + i));
    }
    text
}

/// The cases for `tag`, or none.
pub fn cases(engine: &Engine, tag: &str) -> Vec<Value> {
    let base = first_input(engine, tag);
    let id = tag.split('@').next().unwrap_or(tag);
    let case = |name: &str, input: Value| json!({ "name": name, "input": input });
    match id {
        "evm.vm.execute" => ["1000000", "30000000"]
            .iter()
            .map(|gas| {
                let mut i = base.clone();
                i["code"] = json!("0x5b5f56");
                i["gas_limit"] = json!(gas);
                case(&format!("loop-{gas}-gas"), i)
            })
            .collect(),
        "evm.contract.diagram" | "evm.natspec.docs" => {
            let src = base["source"].as_str().unwrap_or_default();
            [5, 25]
                .iter()
                .map(|n| {
                    let mut i = base.clone();
                    i["source"] = json!(scale_source(src, *n));
                    case(&format!("source-x{n}"), i)
                })
                .collect()
        }
        "evm.abi.sdk" | "evm.abi.openapi" => [5, 25]
            .iter()
            .map(|n| {
                let mut i = base.clone();
                i["abi"] = scale_abi(&base["abi"], *n);
                case(&format!("abi-x{n}"), i)
            })
            .collect(),
        "evm.bytecode.decompile" => {
            let code = base["bytecode"]
                .as_str()
                .unwrap_or("0x")
                .trim_start_matches("0x");
            let big = code
                .repeat((2 * 24_576) / code.len().max(2))
                .chars()
                .take(2 * 24_576)
                .collect::<String>();
            vec![case("max-code", json!({ "bytecode": format!("0x{big}") }))]
        }
        "evm.storage.diff" => {
            let mut i = base.clone();
            i["old"] = scale_layout(&base["old"], 100);
            i["new"] = scale_layout(&base["new"], 100);
            vec![case("layouts-x100", i)]
        }
        "evm.lp.backtest" => {
            let series: Vec<Value> = (0..20_000)
                .map(|i| json!({ "price": format!("{}", 2000 + (i % 200)), "volume": "100000" }))
                .collect();
            let mut i = base.clone();
            i["series"] = Value::Array(series);
            vec![case("series-20000", i)]
        }
        "evm.lp.optimize" => {
            let mut i = base.clone();
            i["paths"] = json!(1000);
            i["periods"] = json!(365);
            vec![case("1000-paths-365-periods", i)]
        }
        "evm.merkle.distribution" => {
            let mut v = case("csv-50000-rows", json!({ "upload_id": "upl_stress" }));
            v["uploads"] = json!({ "upl_stress": csv(50_000) });
            v["chunk"] = json!(65_536);
            vec![v]
        }
        _ => Vec::new(),
    }
}
