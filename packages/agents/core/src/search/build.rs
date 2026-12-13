//! Building search documents: the text helpers `fnchain-docs` uses for
//! `search.json`, and documents made straight from an `McpData` (tests and the
//! local dev fixture, which have no `search.json` of their own).

use super::{Doc, Fields, vocab};
use crate::data::McpData;
use serde_json::Value;

/// Docs links are relative to the deployment's own site (ADR-054).
pub const SITE: &str = "";

/// Property names, titles, descriptions and enum values of a JSON Schema, in order.
pub fn schema_text(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                match k.as_str() {
                    "properties" | "$defs" | "definitions" => {
                        if let Value::Object(props) = x {
                            for (name, sub) in props {
                                out.push(name.clone());
                                schema_text(sub, out);
                            }
                        }
                    }
                    "description" | "title" => {
                        if let Value::String(s) = x {
                            out.push(s.clone());
                        }
                    }
                    "enum" | "const" => match x {
                        Value::String(s) => out.push(s.clone()),
                        Value::Array(a) => {
                            out.extend(a.iter().filter_map(Value::as_str).map(str::to_string))
                        }
                        _ => {}
                    },
                    "$schema" | "$ref" | "type" | "pattern" | "format" => {}
                    _ => schema_text(x, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| schema_text(x, out)),
        _ => {}
    }
}

/// Keys and short words of an example. Hex and other long values are left out:
/// they are noise to a search and make the index big.
pub fn example_text(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                example_text(x, out);
            }
        }
        Value::Array(a) => a.iter().take(3).for_each(|x| example_text(x, out)),
        Value::String(s) if s.len() <= 40 && !s.starts_with("0x") => out.push(s.clone()),
        _ => {}
    }
}

/// One document per action of the MCP data.
pub fn from_mcp(data: &McpData) -> Vec<Doc> {
    let mut out = Vec::new();
    for r in &data.resources {
        for a in &r.actions {
            let d = a.default_version();
            let mut schema = Vec::new();
            let mut examples = Vec::new();
            let mut errors: Vec<String> = Vec::new();
            let mut versions = Vec::new();
            for v in &a.versions {
                schema_text(&v.input_schema, &mut schema);
                schema_text(&v.output_schema, &mut schema);
                example_text(&v.example, &mut examples);
                errors.extend(
                    v.errors
                        .iter()
                        .filter(|e| !errors.contains(e))
                        .cloned()
                        .collect::<Vec<_>>(),
                );
                versions.push(format!(
                    "v{} {} {} {}",
                    v.major, v.version, v.status, v.credit_tier
                ));
            }
            let endpoint = format!("{} {}", a.method, a.path);
            out.push(Doc {
                id: a.api_id.clone(),
                kind: "api".into(),
                chain: r.chain().to_string(),
                status: d.map(|v| v.status.clone()).unwrap_or_default(),
                summary: a.summary.clone(),
                endpoint: Some(endpoint.clone()),
                command: None,
                credits: d.and_then(|v| v.credits).map(|c| c.to_string()),
                docs: format!("{SITE}/docs/api/{}", a.api_id),
                fields: Fields {
                    id: a.api_id.clone(),
                    name: a.name.clone(),
                    summary: a.summary.clone(),
                    description: format!("{} {endpoint}", a.description),
                    tags: vocab::tags(&a.api_id, r.chain()),
                    schema: schema.join(" "),
                    examples: examples.join(" "),
                    errors: errors.join(" "),
                    versions: versions.join(" "),
                },
            });
        }
    }
    out
}
