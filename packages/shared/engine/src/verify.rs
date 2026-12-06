//! Golden vectors (FR-API-4): every API version ships at least one, and every
//! vector is run against the handler. Each domain core calls `verify_vectors`
//! from one test, so a new API is covered without writing a new test.

use crate::{Ctx, Engine, Recorded, RecordedTools};
use serde_json::Value;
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

/// Run every vector of every API. A vector holds `output` (exact JSON) or
/// `error` (the expected code), and optionally `rpc` (recorded node answers).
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
            let rpc = v
                .get("rpc")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let tools = v
                .get("tools")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let ctx = Ctx::new("req_vector", Rc::new(Recorded(rpc)))
                .with_tools(Rc::new(RecordedTools(tools)));
            let input = v.get("input").cloned().unwrap_or(Value::Null);
            let got = futures::executor::block_on(api.call(input, ctx));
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
