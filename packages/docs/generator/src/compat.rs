//! Backward-compatibility check between two JSON Schemas (ADR-023).
//!
//! Inside a major version:
//! - input: a property may not be removed or retyped, and no new property may
//!   become required (old callers would fail);
//! - output: a property may not be removed, retyped or made optional (old
//!   readers would break). New output properties are fine.

use serde_json::{Map, Value};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Input,
    Output,
}

/// Breaking changes from `old` to `new`, as readable lines. Empty = compatible.
pub fn breaking(side: Side, old: &Value, new: &Value) -> Vec<String> {
    let mut out = Vec::new();
    walk(side, old, old, new, new, "$", 0, &mut out);
    out
}

fn deref<'a>(root: &'a Value, v: &'a Value) -> &'a Value {
    let mut cur = v;
    for _ in 0..16 {
        let Some(r) = cur.get("$ref").and_then(Value::as_str) else {
            return cur;
        };
        let Some(name) = r.strip_prefix("#/$defs/") else {
            return cur;
        };
        match root.pointer(&format!("/$defs/{name}")) {
            Some(next) => cur = next,
            None => return cur,
        }
    }
    cur
}

fn types(v: &Value) -> BTreeSet<String> {
    match v.get("type") {
        Some(Value::String(s)) => [s.clone()].into(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => BTreeSet::new(),
    }
}

fn enum_set(v: &Value) -> Option<BTreeSet<String>> {
    v.get("enum")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(Value::to_string).collect())
}

fn props(v: &Value) -> Map<String, Value> {
    v.get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn required(v: &Value) -> BTreeSet<String> {
    v.get("required")
        .and_then(Value::as_array)
        .map_or_else(BTreeSet::new, |a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
}

#[allow(clippy::too_many_arguments)]
fn walk(
    side: Side,
    oroot: &Value,
    old: &Value,
    nroot: &Value,
    new: &Value,
    path: &str,
    depth: u32,
    out: &mut Vec<String>,
) {
    if depth > 32 {
        return;
    }
    let (o, n) = (deref(oroot, old), deref(nroot, new));
    let (ot, nt) = (types(o), types(n));
    if !ot.is_empty() && !nt.is_empty() {
        let ok = match side {
            Side::Input => ot.is_subset(&nt),
            Side::Output => nt.is_subset(&ot),
        };
        if !ok {
            out.push(format!("{path}: type changed from {ot:?} to {nt:?}"));
        }
    }
    if let (Some(oe), Some(ne)) = (enum_set(o), enum_set(n)) {
        let ok = match side {
            Side::Input => oe.is_subset(&ne),
            Side::Output => ne.is_subset(&oe),
        };
        if !ok {
            out.push(format!("{path}: allowed values changed"));
        }
    }
    let (op, np) = (props(o), props(n));
    let (or, nr) = (required(o), required(n));
    for (k, ov) in &op {
        let p = format!("{path}.{k}");
        match np.get(k) {
            None => out.push(format!("{p}: removed")),
            Some(nv) => walk(side, oroot, ov, nroot, nv, &p, depth + 1, out),
        }
    }
    match side {
        Side::Input => {
            for k in nr.difference(&or) {
                out.push(format!("{path}.{k}: newly required"));
            }
        }
        Side::Output => {
            for k in or.difference(&nr) {
                out.push(format!("{path}.{k}: no longer always present"));
            }
        }
    }
    if let (Some(oi), Some(ni)) = (o.get("items"), n.get("items")) {
        walk(
            side,
            oroot,
            oi,
            nroot,
            ni,
            &format!("{path}[]"),
            depth + 1,
            out,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn obj(props: Value, req: &[&str]) -> Value {
        json!({ "type": "object", "properties": props, "required": req })
    }

    #[test]
    fn input_rules() {
        let old = obj(json!({ "a": { "type": "string" } }), &["a"]);
        let add_optional = obj(
            json!({ "a": { "type": "string" }, "b": { "type": "integer" } }),
            &["a"],
        );
        assert!(breaking(Side::Input, &old, &add_optional).is_empty());
        let add_required = obj(
            json!({ "a": { "type": "string" }, "b": { "type": "integer" } }),
            &["a", "b"],
        );
        assert_eq!(
            breaking(Side::Input, &old, &add_required),
            vec!["$.b: newly required"]
        );
        let removed = obj(json!({}), &[]);
        assert_eq!(breaking(Side::Input, &old, &removed), vec!["$.a: removed"]);
        let widened = obj(json!({ "a": { "type": ["string", "null"] } }), &[]);
        assert!(breaking(Side::Input, &old, &widened).is_empty());
    }

    #[test]
    fn output_rules() {
        let old = obj(json!({ "a": { "type": "string" } }), &["a"]);
        let added = obj(
            json!({ "a": { "type": "string" }, "b": { "type": "string" } }),
            &["a", "b"],
        );
        assert!(breaking(Side::Output, &old, &added).is_empty());
        let optional = obj(json!({ "a": { "type": "string" } }), &[]);
        assert_eq!(
            breaking(Side::Output, &old, &optional),
            vec!["$.a: no longer always present"]
        );
        let retyped = obj(json!({ "a": { "type": "integer" } }), &["a"]);
        assert_eq!(breaking(Side::Output, &old, &retyped).len(), 1);
    }

    #[test]
    fn follows_refs() {
        let old = json!({ "$ref": "#/$defs/T", "$defs": { "T": obj(json!({ "x": { "type": "string" } }), &["x"]) } });
        let new = json!({ "$ref": "#/$defs/T", "$defs": { "T": obj(json!({}), &[]) } });
        assert_eq!(breaking(Side::Output, &old, &new).len(), 2);
    }
}
