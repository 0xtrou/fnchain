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
    #[serde(default)]
    pub name_vi: String,
    pub chain: String,
    #[serde(default)]
    pub io_vi: String,
    pub group: String,
    pub runtime: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub credit_tier: String,
    pub credits_per_call: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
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
    /// Job APIs end their endpoint with `(job)` or `(job, quoted)`.
    pub fn is_job(&self) -> bool {
        self.endpoint.contains("(job")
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

    #[test]
    fn jobs() {
        let c = Catalog::get();
        assert!(c.api("evm.compile").unwrap().is_job());
        assert!(!c.api("evm.tx.decode").unwrap().is_job());
        assert!(c.api("evm.create2.salt").unwrap().is_quoted());
    }
}
