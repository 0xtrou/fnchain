//! The MCP Skills extension (`io.modelcontextprotocol/skills`, SEP-2640) for one
//! skill, `fnchain`, compiled in from `packages/agents/core/skill/`.
//!
//! Each file is also an ordinary resource at `skill://fnchain/<path>`, so a
//! client without the extension still reads it with `resources/read`.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// Extension id in `capabilities.extensions`.
pub const EXTENSION: &str = "io.modelcontextprotocol/skills";
/// The skill's name: the last segment of its path, equal to `frontmatter.name`.
pub const NAME: &str = "fnchain";
/// URI of the skill's `SKILL.md`.
pub const ENTRY: &str = "skill://fnchain/SKILL.md";

/// The skill's files: path inside the skill directory, then the bytes.
pub const FILES: [(&str, &str); 2] = [
    ("SKILL.md", include_str!("../skill/SKILL.md")),
    (
        "references/REFERENCE.md",
        include_str!("../skill/references/REFERENCE.md"),
    ),
];

/// Extension settings for `initialize`. Always an explicit object: some clients
/// fail on an empty one (ADR-034, known client issues).
pub fn settings() -> Value {
    json!({ "directoryRead": false })
}

/// `skill://fnchain/<path>`.
pub fn uri(path: &str) -> String {
    format!("skill://{NAME}/{path}")
}

/// One skill file by URI.
pub fn file(uri_wanted: &str) -> Option<(&'static str, &'static str)> {
    FILES.iter().copied().find(|(p, _)| uri(p) == uri_wanted)
}

/// `sha256:{64 lowercase hex}` of the raw bytes.
pub fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

/// The YAML frontmatter of `SKILL.md` as JSON. The file keeps it to flat
/// `key: value` lines, so this reads it without a YAML parser.
pub fn frontmatter() -> Value {
    let text = FILES[0].1;
    let mut out = Map::new();
    let body = text.strip_prefix("---\n").unwrap_or("");
    for line in body.lines().take_while(|l| *l != "---") {
        if let Some((k, v)) = line.split_once(':') {
            out.insert(k.trim().to_string(), Value::String(v.trim().to_string()));
        }
    }
    Value::Object(out)
}

/// The skill entry shared by `skills/list` and `skills/get`.
pub fn entry() -> Value {
    let resources: Vec<Value> = FILES
        .iter()
        .map(|(p, text)| json!({ "uri": uri(p), "digest": digest(text.as_bytes()), "size": text.len() }))
        .collect();
    json!({ "uri": ENTRY, "frontmatter": frontmatter(), "resources": resources })
}

/// `skills/list`: one page, no `nextCursor`.
pub fn list() -> Value {
    json!({ "skills": [entry()] })
}

/// `skills/get` for a `SKILL.md` URI.
pub fn get(uri_wanted: &str) -> Option<Value> {
    (uri_wanted == ENTRY).then(|| json!({ "skill": entry() }))
}
