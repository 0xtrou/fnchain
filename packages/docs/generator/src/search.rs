//! `search.json`: the documents of the full-text search shared by MCP,
//! `GET /v1/search` and the CLI (`fnchain_agents_core::search`). One document
//! per live API and per local tool, with every piece of text an agent may
//! search by.

use crate::live::Live;
use fnchain_agents_core::search::build::{SITE, example_text, schema_text};
use fnchain_agents_core::search::{Doc, Fields, vocab};
use fnchain_shared_core::VERSION;
use fnchain_shared_core::catalog::{ApiEntry, Catalog};
use serde_json::{Value, json};

fn tags(entry: &ApiEntry) -> String {
    let group = Catalog::get()
        .groups
        .iter()
        .find(|g| g.id == entry.group)
        .map(|g| g.name.clone())
        .unwrap_or_default();
    [
        vocab::tags(&entry.id, &entry.chain),
        group,
        entry.dependencies.join(" "),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

fn api_doc(api: &Live) -> Doc {
    let d = api.default();
    let e = api.entry;
    let mut schema = Vec::new();
    let mut examples = Vec::new();
    let mut errors = Vec::new();
    let mut versions = Vec::new();
    for v in &api.versions {
        schema_text(&v.spec.input_schema, &mut schema);
        schema_text(&v.spec.output_schema, &mut schema);
        for ex in &v.spec.examples {
            examples.push(ex.name.clone());
            example_text(&ex.input, &mut examples);
        }
        for err in &v.spec.errors {
            if !errors.contains(&err.code) {
                errors.push(err.code);
            }
        }
        versions.push(format!(
            "v{} {} {} {} {}",
            v.major,
            v.spec.version,
            v.status(),
            v.cat.credit_tier,
            if v.major == d.major {
                ""
            } else {
                v.spec.summary
            }
        ));
    }
    schema.dedup();
    examples.dedup();
    let endpoint = format!("{} {}", e.method(), e.paths().join(", "));
    Doc {
        id: e.id.clone(),
        kind: "api".into(),
        chain: e.chain.clone(),
        status: d.status().into(),
        summary: d.spec.summary.into(),
        endpoint: Some(endpoint.clone()),
        command: None,
        credits: d.credits().map(|c| c.to_string()),
        docs: format!("{SITE}/docs/api/{}", e.id),
        fields: Fields {
            id: e.id.clone(),
            name: e.name.clone(),
            summary: d.spec.summary.into(),
            description: format!("{} {} {endpoint}", d.spec.description, e.io),
            tags: tags(e),
            schema: schema.join(" "),
            examples: examples.join(" "),
            errors: errors.join(" "),
            versions: versions.join(" ").trim().to_string(),
        },
    }
}

fn local_doc(e: &ApiEntry) -> Option<Doc> {
    let l = e.local.as_ref()?;
    Some(Doc {
        id: e.id.clone(),
        kind: "local".into(),
        chain: e.chain.clone(),
        status: "local".into(),
        summary: format!("{}. Free, runs in the CLI.", e.name),
        endpoint: None,
        command: Some(l.command.clone()),
        credits: None,
        docs: format!("{SITE}/docs/api/{}", e.id),
        fields: Fields {
            id: e.id.clone(),
            name: format!("{} {}", e.name, l.command),
            summary: e.name.clone(),
            description: format!(
                "{} {}. Runs in the Fnchain CLI on your machine, free, no key.",
                e.io, l.output
            ),
            tags: format!("{} local cli free offline", tags(e)),
            schema: l.input.clone(),
            examples: l.example.clone(),
            errors: "local_tool".into(),
            versions: String::new(),
        },
    })
}

/// Every document, live APIs first in catalog order, then local tools.
pub fn docs(live: &[Live]) -> Vec<Doc> {
    let mut out: Vec<Doc> = live.iter().map(api_doc).collect();
    out.extend(crate::local::tools().into_iter().filter_map(local_doc));
    out
}

pub fn json(live: &[Live]) -> Value {
    json!({ "version": VERSION, "docs": docs(live) })
}
