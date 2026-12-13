//! The documented contract of one API version. Built only by the API engine
//! (`fnchain-shared-engine`, ADR-027) from an `ApiBuilder`; `packages/docs` turns
//! it into the reference (ADR-020). Examples are the golden vectors, so every
//! documented example is tested.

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
    /// Semantic version of this API's contract (ADR-025). Bump the major for a
    /// breaking change to input or output, the minor for any schema change
    /// that stays compatible, the patch for a fix with the same schemas.
    /// `docs:check` enforces this against `versions.lock.json`.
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
    /// `evm.tx.decode@1.2.0`, as sent in `X-Api-Version`.
    pub fn tag(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
}

/// Parse `MAJOR.MINOR.PATCH`.
pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let mut p = v.split('.');
    let out = (
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
    );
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
