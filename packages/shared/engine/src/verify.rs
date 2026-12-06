//! Golden vectors (FR-API-4): every API version ships at least one, and every
//! vector is run against the handler. Each domain core calls `verify_vectors`
//! from one test, so a new API is covered without writing a new test.

use crate::{Api, Ctx, Engine, MemIo, Recorded, RecordedTools};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::rc::Rc;

/// One vector that did not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorFailure {
    pub api: String,
    pub vector: String,
    pub reason: String,
}

impl std::fmt::Display for VectorFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} / {}: {}", self.api, self.vector, self.reason)
    }
}

/// A vector may keep a large string out of its file: `output_digest` maps a JSON
/// pointer (`/data`) to the SHA-256 of the string the API returns there. Those
/// strings are checked by digest and removed from the output before it is
/// compared with `output`. Returns the reason when a digest does not match.
/// Check the `output_digest` entries of a vector (SHA-256 of image or file
/// fields) against `have` and replace those fields with their digest, so the
/// rest of the output can be compared as JSON.
pub fn strip_digests(want: &Value, have: &mut Value) -> Result<(), String> {
    let Some(Value::Object(map)) = want.get("output_digest") else {
        return Ok(());
    };
    for (ptr, digest) in map {
        let got = have
            .pointer(ptr)
            .and_then(Value::as_str)
            .map(|s| hex::encode(Sha256::digest(s.as_bytes())))
            .ok_or_else(|| format!("no string at {ptr}"))?;
        if Some(got.as_str()) != digest.as_str() {
            return Err(format!("{ptr}: sha256 is {got}, vector has {digest}"));
        }
        if let Some((parent, key)) = ptr.rsplit_once('/')
            && let Some(Value::Object(o)) = have.pointer_mut(parent)
        {
            o.remove(key);
        }
    }
    Ok(())
}

/// Run every vector of every API. A vector holds `output` (exact JSON) or
/// `error` (the expected code), and optionally `rpc` (recorded node answers)
/// `output_digest` (see [`strip_digests`]) and `ctx` (`{ "white_label": true }`).
pub fn verify_vectors(engine: &Engine) -> Vec<VectorFailure> {
    let mut out = Vec::new();
    for api in engine.apis() {
        let tag = api.tag();
        let vectors = api.examples();
        if vectors.is_empty() {
            out.push(VectorFailure {
                api: tag.clone(),
                vector: "-".into(),
                reason: "no golden vectors".into(),
            });
        }
        for v in vectors {
            let name = v
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("unnamed")
                .to_string();
            let fail = |reason: String| VectorFailure {
                api: tag.clone(),
                vector: name.clone(),
                reason,
            };
            let (mut got, io) = run_vector(api, &v);
            if let Ok(have) = got.as_mut()
                && let Err(reason) = strip_digests(&v, have)
            {
                out.push(fail(reason));
                continue;
            }
            if api.is_job()
                && got.is_ok()
                && let Some(why) = dataset_differs(&v, &io)
            {
                out.push(fail(why));
            }
            match (v.get("output"), v.get("error").and_then(Value::as_str), got) {
                (Some(want), _, Ok(have)) if *want == have => {}
                (Some(want), _, Ok(have)) => out.push(fail(format!(
                    "output differs\n  want {want}\n  have {have}"
                ))),
                (Some(_), _, Err(e)) => {
                    out.push(fail(format!("failed with {}: {}", e.code(), e.message)))
                }
                (None, Some(code), Err(e)) if e.code() == code => {}
                (None, Some(code), Err(e)) => {
                    out.push(fail(format!("want error {code}, got {}", e.code())))
                }
                (None, Some(code), Ok(have)) => {
                    out.push(fail(format!("want error {code}, got output {have}")))
                }
                (None, None, _) => out.push(fail("vector has neither output nor error".into())),
            }
        }
    }
    out
}

/// Run one golden vector against an API, with its recorded node and tool answers and its
/// in-memory uploads. Shared by [`verify_vectors`] and the timing run.
pub(crate) fn run_vector(
    api: &Api,
    v: &Value,
) -> (Result<Value, snapfzz_shared_core::ApiError>, MemIo) {
    let list = |k: &str| {
        v.get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let white_label = v
        .pointer("/ctx/white_label")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ctx = Ctx::new("req_vector", Rc::new(Recorded(list("rpc"))))
        .with_tools(Rc::new(RecordedTools(list("tools"))))
        .with_white_label(white_label);
    let input = v.get("input").cloned().unwrap_or(Value::Null);
    let io = job_io(v);
    let got = if api.is_job() {
        futures::executor::block_on(api.job_run(input, ctx, Rc::new(io.clone())))
    } else {
        futures::executor::block_on(api.call(input, ctx))
    };
    (got, io)
}

/// The in-memory I/O of a job vector: `uploads` (`{id: text}`) served in
/// `chunk`-byte pieces (default 7, so records straddle chunks).
fn job_io(v: &Value) -> MemIo {
    let uploads: BTreeMap<String, Vec<u8>> = v
        .get("uploads")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, t)| t.as_str().map(|t| (k.clone(), t.as_bytes().to_vec())))
                .collect()
        })
        .unwrap_or_default();
    let chunk = v.get("chunk").and_then(Value::as_u64).unwrap_or(7) as usize;
    MemIo::with_uploads(uploads, chunk)
}

/// A job vector with `output` also pins the result file as `dataset`: an array
/// of JSON lines (NDJSON) or the exact text (CSV), or by `dataset_sha256`, the
/// SHA-256 of its bytes, for a binary file such as a PDF.
fn dataset_differs(v: &Value, io: &MemIo) -> Option<String> {
    v.get("output")?;
    let Some(file) = io.file() else {
        return Some("job wrote no result file".into());
    };
    let text = String::from_utf8_lossy(&file.bytes).to_string();
    if let Some(hash) = v.get("dataset_sha256").and_then(Value::as_str) {
        let have = hex::encode(Sha256::digest(&file.bytes));
        return (have != hash).then(|| format!("result file sha256 is {have}, vector has {hash}"));
    }
    let Some(want) = v.get("dataset") else {
        return Some("job vector has no `dataset`".into());
    };
    match want {
        Value::String(t) if *t == text => None,
        Value::String(t) => Some(format!(
            "dataset text differs\n  want {t:?}\n  have {text:?}"
        )),
        Value::Array(lines) => {
            let have: Vec<Value> = text
                .lines()
                .map(|l| serde_json::from_str(l).unwrap_or(Value::String(l.into())))
                .collect();
            (have != *lines).then(|| {
                format!(
                    "dataset differs\n  want {}\n  have {}",
                    Value::Array(lines.clone()),
                    Value::Array(have)
                )
            })
        }
        _ => Some("`dataset` must be a string or an array".into()),
    }
}
