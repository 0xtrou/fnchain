//! `packages/docs/versions.lock.json`: the released contract of every live
//! major (ADR-025). Within a major, minor and patch releases must stay
//! backward compatible:
//! - a schema change needs a higher minor (or major) than the locked version;
//! - a stable or deprecated major may not break callers (see `compat`);
//! - a version never goes down.
//!
//! Beta majors may change freely; the lock still records them.

use crate::compat::{Side, breaking};
use crate::live::Live;
use serde_json::{Map, Value, json};
use snapfzz_shared_core::catalog::VersionStatus;
use snapfzz_shared_core::spec::parse_semver;

pub const LOCK_PATH: &str = "versions.lock.json";

/// The new lock, or every rule broken against the old one.
pub fn lock(apis: &[Live], old: &Value) -> Result<Value, String> {
    let mut problems = Vec::new();
    let mut out = Map::new();
    for api in apis {
        for v in &api.versions {
            let key = format!("{}@{}", api.id(), v.major);
            let entry = json!({
                "version": v.spec.version,
                "status": v.status(),
                "input": v.spec.input_schema,
                "output": v.spec.output_schema,
            });
            if let Some(prev) = old.get(&key) {
                problems.extend(compare(&key, prev, &entry, v.cat.status));
            }
            out.insert(key, entry);
        }
    }
    if problems.is_empty() {
        Ok(Value::Object(out))
    } else {
        Err(problems.join("\n"))
    }
}

fn semver(v: &Value) -> (u64, u64, u64) {
    v.get("version")
        .and_then(Value::as_str)
        .and_then(parse_semver)
        .unwrap_or_default()
}

fn compare(key: &str, prev: &Value, next: &Value, status: VersionStatus) -> Vec<String> {
    let mut out = Vec::new();
    let (p, n) = (semver(prev), semver(next));
    if n < p {
        out.push(format!("{key}: version went down from {p:?} to {n:?}"));
    }
    let changed =
        prev.get("input") != next.get("input") || prev.get("output") != next.get("output");
    if changed && (n.0, n.1) <= (p.0, p.1) {
        out.push(format!(
            "{key}: schemas changed, so bump the minor version (locked {}.{}.{})",
            p.0, p.1, p.2
        ));
    }
    let locked_beta = prev.get("status").and_then(Value::as_str) == Some("beta");
    if changed && status != VersionStatus::Beta && !locked_beta {
        let null = Value::Null;
        let g = |v: &Value, k: &str| v.get(k).unwrap_or(&null).clone();
        for b in breaking(Side::Input, &g(prev, "input"), &g(next, "input")) {
            out.push(format!(
                "{key}: breaking input change {b}; release a new major instead"
            ));
        }
        for b in breaking(Side::Output, &g(prev, "output"), &g(next, "output")) {
            out.push(format!(
                "{key}: breaking output change {b}; release a new major instead"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(version: &str, status: &str, out_req: &[&str]) -> Value {
        json!({ "version": version, "status": status, "input": { "type": "object" },
            "output": { "type": "object", "properties": { "a": { "type": "string" } }, "required": out_req } })
    }

    #[test]
    fn rules() {
        let stable = VersionStatus::Stable;
        assert!(
            compare(
                "k",
                &e("1.0.0", "stable", &["a"]),
                &e("1.0.1", "stable", &["a"]),
                stable
            )
            .is_empty()
        );
        let r = compare(
            "k",
            &e("1.0.0", "stable", &["a"]),
            &e("1.0.1", "stable", &[]),
            stable,
        );
        assert_eq!(r.len(), 2, "{r:?}");
        let r = compare(
            "k",
            &e("1.0.0", "stable", &["a"]),
            &e("1.1.0", "stable", &[]),
            stable,
        );
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(
            compare(
                "k",
                &e("1.0.0", "beta", &["a"]),
                &e("1.1.0", "beta", &[]),
                VersionStatus::Beta
            )
            .is_empty()
        );
        assert_eq!(
            compare(
                "k",
                &e("1.2.0", "stable", &["a"]),
                &e("1.1.0", "stable", &["a"]),
                stable
            )
            .len(),
            1
        );
    }
}
