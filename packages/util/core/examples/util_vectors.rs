//! Maintainer tool: recompute the `output` of every vector in `packages/util/vectors`
//! and write PNG previews. Run after a deliberate change to a renderer, then review the diff.
//!
//! ```text
//! cargo run -p snapfzz-util-core --example util_vectors [-- <preview dir>]
//! ```
//! A vector keeps its `name`, `input`, `source` and `ctx`; `output` and `output_digest` are rewritten.
//! A vector with `"digest": true` stores PNG data by SHA-256 only. A vector with `error` is left alone.

use base64::Engine as _;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use snapfzz_shared_engine::{Ctx, MemIo, Recorded};
use std::{fs, path::Path, rc::Rc};

fn main() {
    let preview = std::env::args().nth(1);
    let engine = snapfzz_util_core::engine();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let Some(id) = name.strip_suffix(".v1.json") else {
            continue;
        };
        let mut vectors: Vec<Value> =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        for v in &mut vectors {
            if v.get("error").is_some() {
                continue;
            }
            let rpc = v
                .get("rpc")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let white = v
                .pointer("/ctx/white_label")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let ctx = Ctx::new("req_vector", Rc::new(Recorded(rpc))).with_white_label(white);
            let input = v["input"].clone();
            let started = std::time::Instant::now();
            let job = engine.apis().find(|a| a.id == id).filter(|a| a.is_job());
            let io = MemIo::new();
            let (mut out, _) = match job {
                Some(api) => (
                    futures::executor::block_on(api.job_run(input, ctx, Rc::new(io.clone())))
                        .unwrap_or_else(|e| panic!("{id} / {}: {}", v["name"], e.message)),
                    (),
                ),
                None => {
                    let (o, _) = futures::executor::block_on(engine.dispatch(id, 1, input, ctx))
                        .unwrap_or_else(|e| panic!("{id} / {}: {}", v["name"], e.message));
                    (o, ())
                }
            };
            println!(
                "  {:<36} {:>7.1} ms  {:>8} bytes  {}x{} {}",
                v["name"].as_str().unwrap_or(""),
                started.elapsed().as_secs_f64() * 1000.0,
                out.pointer("/bytes")
                    .or(out.pointer("/file/bytes"))
                    .cloned()
                    .unwrap_or_default(),
                out["width"],
                out["height"],
                out["format"].as_str().unwrap_or("")
            );
            if let (Some(dir), Some("png")) = (&preview, out["format"].as_str()) {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(out["data"].as_str().unwrap())
                    .unwrap();
                fs::create_dir_all(dir).unwrap();
                fs::write(
                    format!("{dir}/{id}-{}.png", v["name"].as_str().unwrap()),
                    bytes,
                )
                .unwrap();
            }
            if let (Some(dir), Some(b64)) =
                (&preview, out.pointer("/file/data").and_then(Value::as_str))
            {
                fs::create_dir_all(dir).unwrap();
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .unwrap();
                fs::write(
                    format!("{dir}/{id}-{}.pdf", v["name"].as_str().unwrap()),
                    bytes,
                )
                .unwrap();
            }
            if let Some(file) = io.file() {
                let obj = v.as_object_mut().unwrap();
                obj.insert(
                    "dataset_sha256".into(),
                    json!(hex::encode(Sha256::digest(&file.bytes))),
                );
                if let Some(dir) = &preview {
                    fs::create_dir_all(dir).unwrap();
                    fs::write(
                        format!("{dir}/{id}-{}.{}", obj["name"].as_str().unwrap(), file.ext),
                        &file.bytes,
                    )
                    .unwrap();
                }
            }
            let obj = v.as_object_mut().unwrap();
            obj.remove("output_digest");
            if obj.get("digest").and_then(Value::as_bool) == Some(true) {
                let ptr = if out.pointer("/data").is_some_and(Value::is_string) {
                    "/data"
                } else {
                    "/file/data"
                };
                let hash = hex::encode(Sha256::digest(
                    out.pointer(ptr).and_then(Value::as_str).unwrap().as_bytes(),
                ));
                let (parent, key) = ptr.rsplit_once('/').unwrap();
                out.pointer_mut(if parent.is_empty() { "" } else { parent })
                    .and_then(Value::as_object_mut)
                    .unwrap()
                    .remove(key);
                obj.insert("output_digest".into(), json!({ ptr: hash }));
            }
            obj.insert("output".into(), out);
        }
        let lines: Vec<String> = vectors.iter().map(|v| format!("  {v}")).collect();
        fs::write(
            &path,
            format!(
                "[
{}
]
",
                lines.join(
                    ",
"
                )
            ),
        )
        .unwrap();
        println!("{name}: {} vectors", vectors.len());
    }
}
