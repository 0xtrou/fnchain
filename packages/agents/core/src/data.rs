//! The generated `mcp.json` (ADR-020, ADR-022 §4). Search is in [`crate::search`].

use crate::search::Index;
use serde::Deserialize;
use serde_json::Value;
use snapfzz_shared_core::credits::Credits;

/// Compiled in: `snapfzz-docs` writes it, `docs:check` keeps it equal to the code.
#[cfg(not(feature = "dev-fixture"))]
const MCP_JSON: &str = include_str!("../../../docs/generated/mcp.json");
/// Local stack only (`packages/agents/dev`): a small catalog for trying the
/// tools before an API is live. Never enabled in a deployed build.
#[cfg(feature = "dev-fixture")]
const MCP_JSON: &str = include_str!("../tests/fixture.json");

#[derive(Deserialize)]
pub struct McpData {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub resources: Vec<Resource>,
    /// The compiled-in data searches the compiled-in `search.json`.
    #[serde(skip)]
    compiled: bool,
    /// Any other data (tests) searches documents made from itself.
    #[serde(skip)]
    own_index: std::sync::OnceLock<Index>,
}

impl std::fmt::Debug for McpData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpData")
            .field("version", &self.version)
            .field("resources", &self.resources.len())
            .finish()
    }
}

#[derive(Debug, Deserialize)]
pub struct Resource {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub actions: Vec<Action>,
}

#[derive(Debug, Deserialize)]
pub struct Action {
    pub name: String,
    pub api_id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "post")]
    pub method: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub default_major: u32,
    #[serde(default)]
    pub versions: Vec<Ver>,
}

fn post() -> String {
    "POST".into()
}

#[derive(Debug, Deserialize)]
pub struct Ver {
    pub major: u32,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub credit_tier: String,
    /// Credits per call, a credit string (`"0.001"`); `None` when quoted.
    #[serde(default)]
    pub credits: Option<Credits>,
    #[serde(default)]
    pub deprecated_at: Option<String>,
    #[serde(default)]
    pub sunset_at: Option<String>,
    #[serde(default)]
    pub input_schema: Value,
    #[serde(default)]
    pub output_schema: Value,
    #[serde(default)]
    pub example: Value,
    #[serde(default)]
    pub errors: Vec<String>,
}

impl McpData {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// The data compiled into the Worker.
    pub fn get() -> &'static McpData {
        static D: std::sync::OnceLock<McpData> = std::sync::OnceLock::new();
        D.get_or_init(|| {
            let mut d = McpData::parse(MCP_JSON).unwrap_or_else(|_| McpData {
                version: String::new(),
                resources: Vec::new(),
                compiled: false,
                own_index: std::sync::OnceLock::new(),
            });
            d.compiled = !cfg!(feature = "dev-fixture");
            d
        })
    }

    /// The search index for this data (ADR-012 §4).
    pub fn index(&self) -> &Index {
        if self.compiled {
            Index::get()
        } else {
            self.own_index
                .get_or_init(|| Index::new(crate::search::build::from_mcp(self)))
        }
    }

    pub fn resource(&self, name: &str) -> Option<&Resource> {
        self.resources.iter().find(|r| r.name == name)
    }

    /// Resources of one chain (`evm`, `multi`, …), or all.
    pub fn in_chain<'a>(&'a self, chain: Option<&'a str>) -> impl Iterator<Item = &'a Resource> {
        self.resources
            .iter()
            .filter(move |r| chain.is_none_or(|c| r.chain().eq_ignore_ascii_case(c)))
    }

    /// Resource names close to `name`, for "did you mean".
    pub fn suggest(&self, name: &str) -> Vec<&str> {
        let n = name.to_ascii_lowercase();
        let area = n.split('.').next().unwrap_or("");
        self.resources
            .iter()
            .filter(|r| {
                r.name.contains(&n)
                    || n.contains(&r.name)
                    || (!area.is_empty() && r.chain() == area)
            })
            .take(5)
            .map(|r| r.name.as_str())
            .collect()
    }
}

impl Resource {
    /// `evm` for `evm.tx`.
    pub fn chain(&self) -> &str {
        self.name.split('.').next().unwrap_or("")
    }
    pub fn action(&self, name: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.name == name)
    }
}

impl Action {
    pub fn default_version(&self) -> Option<&Ver> {
        self.versions
            .iter()
            .find(|v| v.major == self.default_major)
            .or_else(|| self.versions.last())
    }
    pub fn version(&self, major: u32) -> Option<&Ver> {
        self.versions.iter().find(|v| v.major == major)
    }
    pub fn majors(&self) -> Vec<u32> {
        self.versions.iter().map(|v| v.major).collect()
    }
}
