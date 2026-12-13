//! MCP resources (ADR-034): read-only documents from data compiled into the
//! Worker. Nothing here calls out, so every read answers in well under a second.
//!
//! - `fnchain://catalog`, `fnchain://pricing`, `fnchain://errors`;
//! - `fnchain://api/<api-id>` for each live API;
//! - `skill://fnchain/...`, the files of the `fnchain` skill.

use crate::data::McpData;
use crate::errors;
use crate::{pages, skills};
use fnchain_shared_core::ApiError;
use serde_json::{Value, json};

/// Entries per `resources/list` page.
pub const PAGE_SIZE: usize = 50;
/// Freshness hint on reads (`ttlMs`). Content changes only with a deploy; clients
/// may keep a shorter cache (mcpfs keeps at most 30 s).
pub const TTL_MS: u64 = 300_000;
/// Largest resource body this server returns. A test keeps every page under it.
pub const MAX_BYTES: usize = 64 * 1024;

pub const MARKDOWN: &str = "text/markdown";
const API_PREFIX: &str = "fnchain://api/";

/// One resource with its content.
#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub uri: String,
    pub name: String,
    pub title: String,
    pub description: String,
    pub mime: &'static str,
    pub text: String,
}

impl Doc {
    /// The `resources/list` entry: `size` is the exact byte length of `text`.
    pub fn listing(&self) -> Value {
        json!({ "uri": self.uri, "name": self.name, "title": self.title,
            "description": self.description, "mimeType": self.mime, "size": self.text.len() })
    }
}

fn doc(uri: String, name: &str, title: &str, description: &str, text: String) -> Doc {
    Doc {
        uri,
        name: name.into(),
        title: title.into(),
        description: description.into(),
        mime: MARKDOWN,
        text,
    }
}

/// Every resource, in listing order.
pub fn all(data: &McpData) -> Vec<Doc> {
    let mut out = vec![
        doc(
            "fnchain://catalog".into(),
            "catalog",
            "Catalog",
            "Every live API with its endpoint and credits per call.",
            pages::catalog(data),
        ),
        doc(
            "fnchain://pricing".into(),
            "pricing",
            "Pricing",
            "Plans, credits per call by tier, benefits and draw odds.",
            pages::PRICING_MD.to_string(),
        ),
        doc(
            "fnchain://errors".into(),
            "errors",
            "Error codes",
            "Every error code with its HTTP status, retry rule and fix.",
            pages::errors(),
        ),
    ];
    for r in &data.resources {
        for a in &r.actions {
            out.push(doc(
                format!("{API_PREFIX}{}", a.api_id),
                &a.api_id,
                &a.api_id,
                &a.summary,
                pages::api(r, a),
            ));
        }
    }
    for (path, text) in skills::FILES {
        let (title, description) = if path == "SKILL.md" {
            (
                "Fnchain skill",
                "How an agent finds, calls and reports on Fnchain APIs.",
            )
        } else {
            (
                "Fnchain skill reference",
                "Tools, resources, names, versions and the error object.",
            )
        };
        let name = path.rsplit('/').next().unwrap_or(path);
        out.push(doc(
            skills::uri(path),
            name,
            title,
            description,
            text.to_string(),
        ));
    }
    out
}

/// One resource by URI, rendering only what is asked for.
pub fn find(data: &McpData, uri: &str) -> Option<Doc> {
    if let Some(id) = uri.strip_prefix(API_PREFIX) {
        let r = data
            .resources
            .iter()
            .find(|r| r.actions.iter().any(|a| a.api_id == id))?;
        let a = r.actions.iter().find(|a| a.api_id == id)?;
        return Some(doc(
            uri.into(),
            &a.api_id,
            &a.api_id,
            &a.summary,
            pages::api(r, a),
        ));
    }
    all(data).into_iter().find(|d| d.uri == uri)
}

/// The registered error for a URI this server does not serve.
pub fn unknown_uri(uri: &str) -> ApiError {
    ApiError::new(&errors::UNKNOWN_URI, format!("No resource at `{uri}`."))
}

fn bad_cursor() -> ApiError {
    ApiError::of(&errors::INVALID_CURSOR)
}

/// `resources/list` page. The cursor is the decimal offset, always a string.
pub fn list(data: &McpData, cursor: Option<&Value>, page_size: usize) -> Result<Value, ApiError> {
    let docs = all(data);
    let start = match cursor {
        None | Some(Value::Null) => 0,
        Some(Value::String(s)) => s
            .parse::<usize>()
            .ok()
            .filter(|n| *n > 0 && *n < docs.len())
            .ok_or_else(bad_cursor)?,
        Some(_) => return Err(bad_cursor()),
    };
    let size = page_size.max(1);
    let end = (start + size).min(docs.len());
    let resources: Vec<Value> = docs[start..end].iter().map(Doc::listing).collect();
    let mut out = json!({ "resources": resources });
    if end < docs.len() {
        out["nextCursor"] = json!(end.to_string());
    }
    Ok(out)
}

/// `resources/read`.
pub fn read(data: &McpData, uri: &str) -> Result<Value, ApiError> {
    let d = find(data, uri).ok_or_else(|| unknown_uri(uri))?;
    Ok(json!({
        "contents": [{ "uri": d.uri, "mimeType": d.mime, "text": d.text }],
        "ttlMs": TTL_MS,
    }))
}

/// `resources/templates/list`: one template, the API pages.
pub fn templates() -> Value {
    json!({ "resourceTemplates": [{
        "uriTemplate": "fnchain://api/{api_id}",
        "name": "api",
        "title": "API reference",
        "description": "One API by id, such as evm.tx.decode: endpoint, credits, schemas, example and errors.",
        "mimeType": MARKDOWN,
    }] })
}
