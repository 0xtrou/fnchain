//! The live API versions: every engine's APIs joined with their catalog entry,
//! after checking code, catalog and golden vectors against each other.

use crate::registry;
use serde_json::{Value, json};
use snapfzz_shared_core::catalog::{ApiEntry, ApiVersion, Catalog, VersionStatus};
use snapfzz_shared_core::credits::Credits;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::spec::ApiSpec;
use snapfzz_shared_engine::verify_vectors;
use std::collections::{BTreeMap, BTreeSet};

/// One live major version of an API, as documented.
pub struct Version {
    pub spec: ApiSpec,
    pub major: u32,
    pub cat: ApiVersion,
}

impl Version {
    /// Credits per call (a credit string in JSON); `None` when quoted.
    pub fn credits(&self) -> Option<Credits> {
        Pricing::get()
            .tier(&self.cat.credit_tier)
            .and_then(|t| t.credits)
    }
    pub fn status(&self) -> &'static str {
        match self.cat.status {
            VersionStatus::Beta => "beta",
            VersionStatus::Stable => "stable",
            VersionStatus::Deprecated => "deprecated",
            VersionStatus::Sunset => "sunset",
        }
    }
    /// Lifecycle for MCP, OpenAPI and pages.
    pub fn summary_json(&self) -> Value {
        json!({
            "major": self.major, "version": self.spec.version, "status": self.status(),
            "credit_tier": self.cat.credit_tier, "credits": self.credits(),
            "released_at": self.cat.released_at, "deprecated_at": self.cat.deprecated_at, "sunset_at": self.cat.sunset_at,
        })
    }
}

/// An API with its live versions, oldest major first.
pub struct Live {
    pub entry: &'static ApiEntry,
    pub versions: Vec<Version>,
    default: usize,
}

impl Live {
    pub fn id(&self) -> &str {
        &self.entry.id
    }
    /// The version served without `Snapfzz-Version`: highest stable, else highest beta.
    pub fn default(&self) -> &Version {
        &self.versions[self.default]
    }
}

fn default_index(versions: &[Version]) -> usize {
    let pick = |s: VersionStatus| versions.iter().rposition(|v| v.cat.status == s);
    pick(VersionStatus::Stable)
        .or_else(|| pick(VersionStatus::Beta))
        .unwrap_or(versions.len().saturating_sub(1))
}

pub fn collect() -> Result<Vec<Live>, String> {
    let cat = Catalog::get();
    let mut problems = Vec::new();
    let mut found: BTreeMap<String, Vec<Version>> = BTreeMap::new();
    for engine in registry::engines() {
        let engine = match engine {
            Ok(e) => e,
            Err(e) => {
                problems.push(e);
                continue;
            }
        };
        problems.extend(engine.check_catalog(cat));
        problems.extend(
            verify_vectors(&engine)
                .iter()
                .map(|f| format!("golden vector {f}")),
        );
        for api in engine.apis() {
            let Some(v) = cat
                .api(api.id)
                .and_then(|e| e.versions.iter().find(|v| v.major == api.major))
            else {
                continue;
            };
            let list = found.entry(api.id.to_string()).or_default();
            if list.iter().any(|x| x.major == api.major) {
                problems.push(format!("{}: implemented by two engines", api.tag()));
                continue;
            }
            list.push(Version {
                spec: api.spec(),
                major: api.major,
                cat: v.clone(),
            });
        }
    }
    let mut out = Vec::new();
    for entry in &cat.apis {
        let want: BTreeSet<u32> = entry
            .versions
            .iter()
            .filter(|v| v.status != VersionStatus::Sunset)
            .map(|v| v.major)
            .collect();
        let mut versions = found.remove(&entry.id).unwrap_or_default();
        let have: BTreeSet<u32> = versions.iter().map(|v| v.major).collect();
        for m in want.difference(&have) {
            problems.push(format!("{}: catalog version {m} has no code", entry.id));
        }
        if versions.is_empty() {
            continue;
        }
        versions.sort_by_key(|v| v.major);
        let default = default_index(&versions);
        out.push(Live {
            entry,
            versions,
            default,
        });
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems.join("\n"))
    }
}
