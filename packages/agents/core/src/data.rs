//! The generated `mcp.json` (ADR-020, ADR-022 §4) and the search over it.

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

#[derive(Debug, Deserialize)]
pub struct McpData {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub resources: Vec<Resource>,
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
            McpData::parse(MCP_JSON).unwrap_or(McpData {
                version: String::new(),
                resources: Vec::new(),
            })
        })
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

fn words(q: &str) -> Vec<String> {
    let mut w: Vec<String> = q
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() > 1)
        .map(str::to_string)
        .collect();
    w.sort();
    w.dedup();
    w
}

/// How well an action matches the query words: id and name weigh most, then
/// summary and resource, then description. Each word counts once, at its best field.
fn action_score(resource: &Resource, a: &Action, ws: &[String]) -> u32 {
    let id = a.api_id.to_ascii_lowercase();
    let name = a.name.to_ascii_lowercase();
    let sum = a.summary.to_ascii_lowercase();
    let res = resource.name.to_ascii_lowercase();
    let desc = a.description.to_ascii_lowercase();
    ws.iter()
        .map(|w| {
            if id.contains(w.as_str()) || name.contains(w.as_str()) {
                3
            } else if sum.contains(w.as_str()) || res.contains(w.as_str()) {
                2
            } else if desc.contains(w.as_str()) {
                1
            } else {
                0
            }
        })
        .sum()
}

/// A resource with the actions that match, best first.
pub struct Hit<'a> {
    pub resource: &'a Resource,
    pub score: u32,
    pub actions: Vec<(&'a Action, u32)>,
}

/// Rank resources for a query (ADR-012 §4: one search for `GET /v1/search` and MCP).
pub fn search<'a>(
    data: &'a McpData,
    query: &str,
    chain: Option<&'a str>,
    limit: usize,
) -> Vec<Hit<'a>> {
    let ws = words(query);
    if ws.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit<'a>> = data
        .in_chain(chain)
        .filter_map(|r| {
            let mut actions: Vec<(&Action, u32)> = r
                .actions
                .iter()
                .map(|a| (a, action_score(r, a, &ws)))
                .filter(|(_, s)| *s > 0)
                .collect();
            actions.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.name.cmp(&y.0.name)));
            let best = actions.first()?.1;
            Some(Hit {
                resource: r,
                score: best * 10 + actions.len() as u32,
                actions,
            })
        })
        .collect();
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.resource.name.cmp(&b.resource.name))
    });
    hits.truncate(limit);
    hits
}
