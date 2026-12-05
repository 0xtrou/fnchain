//! The user-facing components the probe checks. Each is reached over its public
//! URL, the same way a customer reaches it: `origin_var` names the Worker
//! variable that holds the origin (`deploy/production.json`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Component {
    /// Stable id, stored in every row. Never renamed.
    pub id: &'static str,
    pub name: &'static str,
    pub origin_var: &'static str,
    pub path: &'static str,
    /// An answer slower than this is `slow`: it worked, but not well.
    pub slow_ms: u32,
}

/// A check with no answer in this time is `down`.
pub const TIMEOUT_MS: u32 = 10_000;

/// In display order. Health routes answer from the Worker itself; the two web
/// pages render on the server, so they get a higher slow limit.
pub const COMPONENTS: &[Component] = &[
    Component {
        id: "website",
        name: "Website",
        origin_var: "SITE_ORIGIN",
        path: "/",
        slow_ms: 3_000,
    },
    Component {
        id: "console",
        name: "Console",
        origin_var: "PLATFORM_ORIGIN",
        path: "/signin",
        slow_ms: 3_000,
    },
    Component {
        id: "api",
        name: "API",
        origin_var: "API_ORIGIN",
        path: "/health",
        slow_ms: 1_500,
    },
    Component {
        id: "mcp",
        name: "MCP server",
        origin_var: "MCP_ORIGIN",
        path: "/health",
        slow_ms: 1_500,
    },
    Component {
        id: "signin",
        name: "Sign-in",
        origin_var: "AUTH_ORIGIN",
        path: "/health",
        slow_ms: 1_500,
    },
    Component {
        id: "billing",
        name: "Billing",
        origin_var: "BILLING_ORIGIN",
        path: "/health",
        slow_ms: 1_500,
    },
    Component {
        id: "usage",
        name: "Usage",
        origin_var: "USAGE_ORIGIN",
        path: "/health",
        slow_ms: 1_500,
    },
];

pub fn by_id(id: &str) -> Option<&'static Component> {
    COMPONENTS.iter().find(|c| c.id == id)
}

/// The URL to check: the origin without a trailing slash, then the path.
pub fn url(origin: &str, c: &Component) -> String {
    format!("{}{}", origin.trim_end_matches('/'), c.path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_short() {
        for (i, c) in COMPONENTS.iter().enumerate() {
            assert!(c.id.len() <= 16 && c.id.chars().all(|ch| ch.is_ascii_lowercase()));
            assert!(COMPONENTS[i + 1..].iter().all(|o| o.id != c.id), "{}", c.id);
            assert!(c.slow_ms < TIMEOUT_MS);
        }
    }

    #[test]
    fn url_joins_origin_and_path() {
        let api = by_id("api").expect("api");
        assert_eq!(
            url("https://api.snapfzz.com/", api),
            "https://api.snapfzz.com/health"
        );
        assert_eq!(by_id("nope"), None);
    }
}
