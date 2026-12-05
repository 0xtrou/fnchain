//! API specs declared in code. Each domain core lists its live APIs here with
//! their Rust input and output types; `packages/docs` turns them into the
//! OpenAPI document, the API reference pages and `llms.txt` (ADR-020).
//! Examples are the golden vectors, so every documented example is tested.

use crate::error::ErrorDef;
use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::Value;

/// One documented example: a golden vector.
#[derive(Debug, Clone)]
pub struct Example {
    pub name: String,
    pub input: Value,
    pub output: Value,
}

/// A live API, as documented.
#[derive(Debug, Clone)]
pub struct ApiSpec {
    /// Catalog id; must exist in `apis.json`.
    pub id: &'static str,
    /// Semantic version of this API's contract (ADR-023). Bump the major for a
    /// breaking change to input or output, the minor for an added field, the
    /// patch for a fix with the same schemas. `docs:check` fails when the
    /// schemas change and the version does not.
    pub version: &'static str,
    /// One line, sentence case, no period.
    pub summary: &'static str,
    /// A short paragraph for people and agents.
    pub description: &'static str,
    pub input_schema: Value,
    pub output_schema: Value,
    pub examples: Vec<Example>,
    /// Domain error codes this API can return (platform codes apply to all).
    pub errors: Vec<&'static ErrorDef>,
}

/// JSON Schema 2020-12 for a type, with definitions inlined under `$defs`.
pub fn schema_of<T: JsonSchema>() -> Value {
    let generator = SchemaSettings::draft2020_12().into_generator();
    serde_json::to_value(generator.into_root_schema_for::<T>()).unwrap_or(Value::Null)
}

impl ApiSpec {
    pub fn new<I: JsonSchema, O: JsonSchema>(
        id: &'static str,
        summary: &'static str,
        description: &'static str,
    ) -> Self {
        ApiSpec {
            id,
            version: "",
            summary,
            description,
            input_schema: schema_of::<I>(),
            output_schema: schema_of::<O>(),
            examples: Vec::new(),
            errors: Vec::new(),
        }
    }
    /// Set the API version (required; the docs generator rejects a spec without one).
    pub fn version(mut self, version: &'static str) -> Self {
        self.version = version;
        self
    }
    /// `evm.tx.decode@1.2.0`, as sent in `X-Api-Version`.
    pub fn tag(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
    pub fn errors(mut self, errors: &[&'static ErrorDef]) -> Self {
        self.errors.extend_from_slice(errors);
        self
    }
    /// Add golden vectors from a JSON file: `[{ "name", "input", "output" }]`.
    pub fn vectors(mut self, json: &str) -> Self {
        if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) {
            for v in items {
                self.examples.push(Example {
                    name: v
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("example")
                        .to_string(),
                    input: v.get("input").cloned().unwrap_or(Value::Null),
                    output: v.get("output").cloned().unwrap_or(Value::Null),
                });
            }
        }
        self
    }
}

/// Parse `MAJOR.MINOR.PATCH`.
pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let mut p = v.split('.');
    let out = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    p.next().is_none().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver() {
        assert_eq!(parse_semver("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("1.2"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);
        assert_eq!(parse_semver("v1.2.3"), None);
    }
}
