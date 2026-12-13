//! The API catalog (`packages/catalog/apis.json`) compiled into every Worker
//! that needs it (ADR-010: catalog first).

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const APIS_JSON: &str = include_str!("../../../catalog/apis.json");

/// Chains that have their own domain package and Worker.
pub const CHAINS: [&str; 5] = ["evm", "solana", "ton", "sui", "bitcoin"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiEntry {
    pub id: String,
    pub endpoint: String,
    /// English display name (ADR-013).
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_vi: String,
    pub chain: String,
    /// English "input → output" line.
    #[serde(default)]
    pub io: String,
    #[serde(default)]
    pub io_vi: String,
    pub group: String,
    pub runtime: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub credit_tier: String,
    /// Credits per call as a decimal string (`"0.001"`); `None` for free local tools.
    pub credits_per_call: Option<crate::credits::Credits>,
    /// Set for tools that run in the CLI on the customer's machine (DEC-062, ADR-041).
    #[serde(default)]
    pub local: Option<LocalTool>,
    /// Released major versions (ADR-025). Empty until the API has code.
    #[serde(default)]
    pub versions: Vec<ApiVersion>,
}

/// How a local tool is used from the CLI. These tools are free and not hosted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalTool {
    /// CLI command, for example `fnchain salt create2`.
    pub command: String,
    pub input: String,
    pub output: String,
    pub example: String,
}

/// Lifecycle of a major version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionStatus {
    Beta,
    Stable,
    Deprecated,
    Sunset,
}

/// Where the compute of an API version runs when it is not the Worker (ADR-045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Host {
    /// The engine host on the operator's VPS: the Worker forwards the call, signed.
    Vps,
}

/// One major version of an API: its own price tier and support dates.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiVersion {
    pub major: u32,
    pub status: VersionStatus,
    pub credit_tier: String,
    /// `YYYY-MM-DD`.
    pub released_at: String,
    pub deprecated_at: Option<String>,
    pub sunset_at: Option<String>,
    /// Set when this version is too heavy for a Worker on the Free plan (about 10 ms of CPU) and
    /// runs on the engine host instead (MEM-046, ADR-045). The catalog is the only place it is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<Host>,
}

impl ApiVersion {
    /// Live on `today` (`YYYY-MM-DD`): not sunset and the sunset date not reached.
    pub fn live_on(&self, today: &str) -> bool {
        self.status != VersionStatus::Sunset && self.sunset_at.as_deref().is_none_or(|d| today < d)
    }
}

/// Max live majors per API (ADR-025).
pub const MAX_LIVE_VERSIONS: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_vi: String,
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    groups: Vec<Group>,
    apis: Vec<ApiEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Seg {
    Lit(String),
    Chain,
}

#[derive(Debug, Clone)]
struct Route {
    method: String,
    segs: Vec<Seg>,
    api: usize,
}

/// A matched request: the API and, for `{chain}` routes, the chain segment.
#[derive(Debug, Clone, Copy)]
pub struct Matched<'a> {
    pub api: &'a ApiEntry,
    pub chain_param: Option<&'a str>,
}

impl<'a> Matched<'a> {
    /// The domain whose Worker serves this call: the `{chain}` segment, the
    /// API's own chain, or `util` for chain-agnostic APIs.
    pub fn domain(&self) -> &'a str {
        if let Some(c) = self.chain_param {
            return c;
        }
        if CHAINS.contains(&self.api.chain.as_str()) {
            self.api.chain.as_str()
        } else {
            "util"
        }
    }
}

#[derive(Debug)]
pub struct Catalog {
    pub groups: Vec<Group>,
    pub apis: Vec<ApiEntry>,
    routes: Vec<Route>,
}

impl ApiEntry {
    /// Pick the version to serve. `requested` is the `Fnchain-Version` header
    /// (`2` or `2.0.0`); `None` gives the default: highest stable, else highest beta.
    pub fn resolve_version(
        &self,
        requested: Option<&str>,
        today: &str,
    ) -> Result<&ApiVersion, crate::ApiError> {
        use crate::{ApiError, codes};
        match requested.map(str::trim).filter(|r| !r.is_empty()) {
            Some(r) => {
                let major: u32 =
                    parse_major(r).ok_or_else(|| ApiError::of(&codes::INVALID_VERSION))?;
                let v = self
                    .versions
                    .iter()
                    .find(|v| v.major == major)
                    .ok_or_else(|| {
                        ApiError::new(
                            &codes::API_VERSION_NOT_FOUND,
                            format!("{} has no version {major}.", self.id),
                        )
                    })?;
                if !v.live_on(today) {
                    return Err(ApiError::new(
                        &codes::API_VERSION_SUNSET,
                        format!("{}@{major} was retired.", self.id),
                    )
                    .with("sunset_at", v.sunset_at.clone().unwrap_or_default()));
                }
                Ok(v)
            }
            None => {
                let live = || self.versions.iter().filter(|v| v.live_on(today));
                live()
                    .filter(|v| v.status == VersionStatus::Stable)
                    .max_by_key(|v| v.major)
                    .or_else(|| {
                        live()
                            .filter(|v| v.status == VersionStatus::Beta)
                            .max_by_key(|v| v.major)
                    })
                    .or_else(|| live().max_by_key(|v| v.major))
                    .ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))
            }
        }
    }

    /// Job APIs end their endpoint with `(job)` or `(job, quoted)`.
    pub fn is_job(&self) -> bool {
        self.endpoint.contains("(job")
    }
    /// Runs in the CLI, free, not served over HTTP.
    pub fn is_local(&self) -> bool {
        self.runtime == "local"
    }
    pub fn is_quoted(&self) -> bool {
        self.endpoint.contains("quoted")
    }
    /// Every path this API answers on. `POST /v1/evm/codec/rlp, /ssz` gives
    /// `/v1/evm/codec/rlp` and `/v1/evm/codec/ssz`.
    pub fn paths(&self) -> Vec<String> {
        let ep = self.endpoint.split(" (").next().unwrap_or(&self.endpoint);
        let rest = ep.split_once(' ').map(|(_, p)| p).unwrap_or(ep);
        let mut out: Vec<String> = Vec::new();
        for (i, part) in rest.split(',').map(str::trim).enumerate() {
            if i == 0 {
                out.push(part.to_string());
            } else if let Some(first) = out.first() {
                let tail = part.trim_start_matches('/');
                let base = first.rsplit_once('/').map(|(b, _)| b).unwrap_or("");
                out.push(format!("{base}/{tail}"));
            }
        }
        out
    }
    pub fn method(&self) -> &str {
        self.endpoint.split(' ').next().unwrap_or("POST")
    }
}

/// `2` or `2.0.0` → 2. Minor and patch are not selectable (ADR-025).
pub fn parse_major(s: &str) -> Option<u32> {
    let s = s.strip_prefix('v').unwrap_or(s);
    match s.split_once('.') {
        None => s.parse().ok(),
        Some((m, rest)) => (rest == "0.0").then(|| m.parse().ok()).flatten(),
    }
}

fn parse_segs(path: &str) -> Vec<Seg> {
    path.trim_matches('/')
        .split('/')
        .map(|s| {
            if s == "{chain}" {
                Seg::Chain
            } else {
                Seg::Lit(s.to_string())
            }
        })
        .collect()
}

impl Catalog {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        let file: CatalogFile = serde_json::from_str(json)?;
        let mut routes = Vec::new();
        for (i, api) in file.apis.iter().enumerate() {
            for p in api.paths() {
                routes.push(Route {
                    method: api.method().to_string(),
                    segs: parse_segs(&p),
                    api: i,
                });
            }
        }
        // Literal routes win over `{chain}` routes.
        routes.sort_by_key(|r| r.segs.iter().filter(|s| **s == Seg::Chain).count());
        Ok(Catalog {
            groups: file.groups,
            apis: file.apis,
            routes,
        })
    }

    /// The catalog compiled into this binary.
    pub fn get() -> &'static Catalog {
        static CAT: OnceLock<Catalog> = OnceLock::new();
        CAT.get_or_init(|| Catalog::parse(APIS_JSON).unwrap_or_else(|e| panic!("apis.json: {e}")))
    }

    /// Where `id` at `major` runs besides the Worker, if anywhere else.
    pub fn host_of(&self, id: &str, major: u32) -> Option<Host> {
        self.api(id)?
            .versions
            .iter()
            .find(|v| v.major == major)?
            .host
    }

    pub fn api(&self, id: &str) -> Option<&ApiEntry> {
        self.apis.iter().find(|a| a.id == id)
    }

    /// Match a request to an API by method and path.
    pub fn route<'a>(&'a self, method: &str, path: &'a str) -> Option<Matched<'a>> {
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        for r in &self.routes {
            if !r.method.eq_ignore_ascii_case(method) || r.segs.len() != parts.len() {
                continue;
            }
            let mut chain = None;
            let ok = r.segs.iter().zip(parts.iter()).all(|(s, p)| match s {
                Seg::Lit(l) => l == p,
                Seg::Chain => {
                    if CHAINS.contains(p) {
                        chain = Some(*p);
                        true
                    } else {
                        false
                    }
                }
            });
            if ok {
                return Some(Matched {
                    api: &self.apis[r.api],
                    chain_param: chain,
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_catalog() {
        let c = Catalog::get();
        assert!(c.apis.len() >= 99);
        assert!(c.api("evm.tx.decode").is_some());
    }

    #[test]
    fn routes_literal_and_chain() {
        let c = Catalog::get();
        let m = c.route("POST", "/v1/evm/tx/decode").unwrap();
        assert_eq!(m.api.id, "evm.tx.decode");
        assert_eq!(m.domain(), "evm");
        let m = c.route("POST", "/v1/evm/tx/build").unwrap();
        assert_eq!(m.api.id, "multi.tx.build");
        assert_eq!(m.domain(), "evm");
        assert!(c.route("POST", "/v1/nope/tx/build").is_none());
        assert!(c.route("GET", "/v1/evm/tx/decode").is_none());
    }

    #[test]
    fn extra_paths() {
        let c = Catalog::get();
        assert_eq!(
            c.route("POST", "/v1/evm/codec/ssz").unwrap().api.id,
            "evm.codec.rlp-ssz"
        );
        assert_eq!(
            c.route("POST", "/v1/evm/codec/rlp").unwrap().api.id,
            "evm.codec.rlp-ssz"
        );
        let m = c.route("POST", "/v1/address/convert").unwrap();
        assert_eq!(m.domain(), "util");
    }

    fn api_with(versions: Vec<ApiVersion>) -> ApiEntry {
        let mut a = Catalog::get().api("evm.tx.decode").cloned().unwrap();
        a.versions = versions;
        a
    }
    fn v(major: u32, status: VersionStatus, sunset: Option<&str>) -> ApiVersion {
        ApiVersion {
            major,
            status,
            credit_tier: "instant".into(),
            released_at: "2026-01-01".into(),
            deprecated_at: None,
            sunset_at: sunset.map(str::to_string),
            host: None,
        }
    }

    #[test]
    fn versions_resolve() {
        let a = api_with(vec![
            v(1, VersionStatus::Deprecated, Some("2027-01-01")),
            v(2, VersionStatus::Stable, None),
            v(3, VersionStatus::Beta, None),
        ]);
        let t = "2026-12-05";
        assert_eq!(a.resolve_version(None, t).unwrap().major, 2);
        assert_eq!(a.resolve_version(Some("3"), t).unwrap().major, 3);
        assert_eq!(a.resolve_version(Some("1.0.0"), t).unwrap().major, 1);
        assert_eq!(
            a.resolve_version(Some("1"), "2027-01-01")
                .unwrap_err()
                .code(),
            "api_version_sunset"
        );
        assert_eq!(
            a.resolve_version(Some("9"), t).unwrap_err().code(),
            "api_version_not_found"
        );
        assert_eq!(
            a.resolve_version(Some("1.2.0"), t).unwrap_err().code(),
            "invalid_version"
        );
        let beta_only = api_with(vec![v(1, VersionStatus::Beta, None)]);
        assert_eq!(beta_only.resolve_version(None, t).unwrap().major, 1);
        assert_eq!(
            api_with(vec![])
                .resolve_version(None, t)
                .unwrap_err()
                .code(),
            "api_not_available"
        );
    }

    #[test]
    fn jobs() {
        let c = Catalog::get();
        assert!(c.api("evm.source.compile").unwrap().is_job());
        assert!(!c.api("evm.tx.decode").unwrap().is_job());
        let salt = c.api("evm.create2.salt").unwrap();
        assert!(salt.is_local() && !salt.is_job() && !salt.is_quoted());
        assert_eq!(salt.local.as_ref().unwrap().command, "fnchain salt create2");
    }

    #[test]
    fn the_host_of_a_version_comes_from_the_catalog() {
        let c = Catalog::get();
        assert_eq!(c.host_of("evm.vm.execute", 1), Some(Host::Vps));
        assert_eq!(c.host_of("evm.merkle.distribution", 1), Some(Host::Vps));
        assert_eq!(c.host_of("evm.tx.decode", 1), None);
        assert_eq!(c.host_of("evm.vm.execute", 9), None, "no such major");
        assert_eq!(c.host_of("nope.nope.nope", 1), None);
        let v: ApiVersion = serde_json::from_str(
            r#"{"major":1,"status":"stable","credit_tier":"instant","released_at":"2026-01-01","deprecated_at":null,"sunset_at":null,"host":"vps"}"#,
        )
        .unwrap();
        assert_eq!(v.host, Some(Host::Vps));
        assert!(serde_json::from_str::<ApiVersion>(r#"{"major":1,"status":"stable","credit_tier":"instant","released_at":"2026-01-01","deprecated_at":null,"sunset_at":null,"host":"mars"}"#).is_err());
        let plain = serde_json::to_string(&v_without_host()).unwrap();
        assert!(
            !plain.contains("host"),
            "an absent host is not written: {plain}"
        );
    }

    fn v_without_host() -> ApiVersion {
        v(1, VersionStatus::Stable, None)
    }
}
