//! The EVM toolchain container (ADR-002, ADR-027). It runs a pinned compiler on
//! standard-JSON input and returns the compiler's JSON output unchanged.
//!
//! The compilers are fixed at image build: `install` downloads each binary from
//! `compilers.json` and checks its SHA-256, and `verify` re-checks them. Nothing
//! is downloaded while a request runs, and a request can only name a version
//! that is in the manifest.

pub mod install;
pub mod run;
pub mod server;

use serde::{Deserialize, Serialize};

/// The manifest baked into the crate; the image carries the same file.
pub const MANIFEST: &str = include_str!("../compilers.json");

/// One pinned compiler binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compiler {
    pub language: String,
    pub version: String,
    pub long_version: String,
    pub url: String,
    pub sha256: String,
}

impl Compiler {
    /// File name inside the compilers directory.
    pub fn file_name(&self) -> String {
        format!("{}-{}", self.language, self.version)
    }
}

#[derive(Debug, Deserialize)]
struct ManifestFile {
    compilers: Vec<Compiler>,
}

/// The pinned compilers, in manifest order.
pub fn compilers() -> Result<Vec<Compiler>, String> {
    serde_json::from_str::<ManifestFile>(MANIFEST)
        .map(|m| m.compilers)
        .map_err(|e| format!("compilers.json: {e}"))
}

/// The pinned compiler for a language and exact version.
pub fn find(language: &str, version: &str) -> Option<Compiler> {
    compilers()
        .ok()?
        .into_iter()
        .find(|c| c.language == language && c.version == version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_well_formed() {
        let all = compilers().unwrap();
        assert!(all.len() >= 10);
        let mut seen = std::collections::BTreeSet::new();
        for c in &all {
            assert!(seen.insert((c.language.clone(), c.version.clone())));
            assert!(["solidity", "vyper"].contains(&c.language.as_str()));
            assert_eq!(c.sha256.len(), 64, "{} checksum", c.version);
            assert!(c.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(c.url.starts_with("https://"));
            assert!(
                c.long_version
                    .starts_with(&format!("{}+commit.", c.version))
            );
        }
    }

    #[test]
    fn find_is_exact() {
        assert!(find("solidity", "0.8.28").is_some());
        assert!(find("solidity", "0.8").is_none());
        assert!(find("vyper", "0.8.28").is_none());
    }
}
