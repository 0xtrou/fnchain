//! The API engine (ADR-027). Every domain builds one `Engine` from its APIs:
//!
//! ```ignore
//! pub fn engine() -> Engine {
//!     Engine::builder("evm")
//!         .api(units::convert_v1())
//!         .api(tx::decode_v1())
//!         .build()
//! }
//! ```
//!
//! The same engine is used by the domain Worker (dispatch), by `cargo test`
//! (golden vectors) and by `fnchain-docs` (specs, versions, catalog check), so the
//! code, its tests and its docs cannot disagree.

mod api;
mod ctx;
mod job;
mod timing;
mod verify;

pub use api::{Api, ApiBuilder};
pub use ctx::{Ctx, NoRpc, NoTools, Recorded, RecordedTools, Rpc, Tools};
pub use job::{Chunks, JobIo, JobPlan, MemFile, MemIo, Output};
pub use timing::{Timing, time_vectors};
pub use verify::{VectorFailure, strip_digests, verify_vectors};

use fnchain_shared_core::catalog::{CHAINS, Catalog, MAX_LIVE_VERSIONS, VersionStatus};
use fnchain_shared_core::spec::parse_semver;
use fnchain_shared_core::{ApiError, codes};
use serde_json::Value;
use std::collections::BTreeMap;

/// A rule the engine's APIs break. Building fails on any of these.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("{0}: id must be <chain>.<area>.<action> in lowercase")]
    BadId(String),
    #[error("{0}: version {1} is not MAJOR.MINOR.PATCH with MAJOR >= 1")]
    BadVersion(String, String),
    #[error("{0}: major {1} is registered twice")]
    Duplicate(String, u32),
    #[error("{0}: more than {MAX_LIVE_VERSIONS} major versions in code")]
    TooManyMajors(String),
    #[error("{0}@{1}: summary is empty")]
    NoSummary(String, String),
}

/// The APIs of one domain, keyed by id and major.
pub struct Engine {
    pub domain: &'static str,
    apis: BTreeMap<(&'static str, u32), Api>,
}

pub struct EngineBuilder {
    domain: &'static str,
    apis: Vec<Api>,
}

impl Engine {
    pub fn builder(domain: &'static str) -> EngineBuilder {
        EngineBuilder {
            domain,
            apis: Vec::new(),
        }
    }

    pub fn apis(&self) -> impl Iterator<Item = &Api> {
        self.apis.values()
    }

    pub fn get(&self, id: &str, major: u32) -> Option<&Api> {
        self.apis
            .iter()
            .find(|((i, m), _)| *i == id && *m == major)
            .map(|(_, a)| a)
    }

    /// Run one call. `major` was resolved by the gateway from the catalog.
    pub async fn dispatch(
        &self,
        id: &str,
        major: u32,
        input: Value,
        ctx: Ctx,
    ) -> Result<(Value, &Api), ApiError> {
        let api = match self.get(id, major) {
            Some(a) => a,
            None if self.apis.keys().any(|(i, _)| *i == id) => {
                return Err(ApiError::new(
                    &codes::API_VERSION_NOT_FOUND,
                    format!("{id} has no version {major}."),
                ));
            }
            None => return Err(ApiError::of(&codes::API_NOT_AVAILABLE)),
        };
        // A job API runs in the queue consumer, never inside a request.
        if api.is_job() {
            return Err(ApiError::new(
                &codes::API_NOT_AVAILABLE,
                format!("{id} runs as an asynchronous job."),
            ));
        }
        let out = api.call(input, ctx).await?;
        Ok((out, api))
    }

    /// Code against catalog (ADR-010, ADR-025), for `fnchain-docs`: every API
    /// version in code is a released, not sunset, catalog version served by
    /// this domain. Dates are the gateway's business; this checks status only,
    /// so the result does not change with the calendar.
    pub fn check_catalog(&self, cat: &Catalog) -> Vec<String> {
        let mut out = Vec::new();
        for api in self.apis() {
            let Some(entry) = cat.api(api.id) else {
                out.push(format!("{}: not in packages/catalog/apis.json", api.id));
                continue;
            };
            let home = if CHAINS.contains(&entry.chain.as_str()) {
                entry.chain.as_str()
            } else {
                "util"
            };
            if home != self.domain && !entry.endpoint.contains("{chain}") {
                out.push(format!(
                    "{}: served by domain {home}, not {}",
                    api.id, self.domain
                ));
            }
            match entry.versions.iter().find(|v| v.major == api.major) {
                None => out.push(format!(
                    "{}: catalog has no version {}",
                    api.tag(),
                    api.major
                )),
                Some(v) if v.status == VersionStatus::Sunset => out.push(format!(
                    "{}: catalog marks version {} sunset; delete its code",
                    api.tag(),
                    api.major
                )),
                Some(_) => {}
            }
        }
        out
    }
}

fn id_ok(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        })
}

impl EngineBuilder {
    pub fn api(mut self, api: Api) -> Self {
        self.apis.push(api);
        self
    }

    /// Validate and index. Fails on the first rule broken, with every problem listed.
    pub fn try_build(self) -> Result<Engine, Vec<EngineError>> {
        let mut errs = Vec::new();
        let mut apis = BTreeMap::new();
        let mut majors: BTreeMap<&str, usize> = BTreeMap::new();
        for api in self.apis {
            if !id_ok(api.id) {
                errs.push(EngineError::BadId(api.id.into()));
            }
            if !matches!(parse_semver(api.version), Some((m, _, _)) if m >= 1) {
                errs.push(EngineError::BadVersion(api.id.into(), api.version.into()));
                continue;
            }
            if api.summary.is_empty() {
                errs.push(EngineError::NoSummary(api.id.into(), api.version.into()));
            }
            *majors.entry(api.id).or_default() += 1;
            let key = (api.id, api.major);
            if apis.contains_key(&key) {
                errs.push(EngineError::Duplicate(api.id.into(), api.major));
                continue;
            }
            apis.insert(key, api);
        }
        for (id, n) in majors {
            if n > MAX_LIVE_VERSIONS {
                errs.push(EngineError::TooManyMajors(id.into()));
            }
        }
        if errs.is_empty() {
            Ok(Engine {
                domain: self.domain,
                apis,
            })
        } else {
            Err(errs)
        }
    }

    /// `try_build` for code paths that cannot fail at runtime: the engine is
    /// checked by `cargo test` and `docs:check` before any deploy. A broken
    /// engine serves nothing rather than half its APIs.
    pub fn build(self) -> Engine {
        let domain = self.domain;
        self.try_build().unwrap_or_else(|_| Engine {
            domain,
            apis: BTreeMap::new(),
        })
    }
}

#[cfg(test)]
mod tests;
