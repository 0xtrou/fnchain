use super::*;

const H: &str = "https://api.snapfzz.com";

fn id(path: &str) -> Option<&'static str> {
    match_severe(&format!("{H}{path}")).map(|s| s.id)
}

#[test]
fn positives() {
    let cases: &[(&str, &str)] = &[
        ("/.env", "dotenv"),
        ("/app/.env.production", "dotenv"),
        ("/.env.bak", "dotenv"),
        ("/.git/config", "vcs"),
        ("/.svn/entries", "vcs"),
        ("/.hg/store", "vcs"),
        ("/.aws/credentials", "credentials"),
        ("/.ssh/id_rsa", "credentials"),
        ("/.npmrc", "credentials"),
        ("/.htpasswd", "credentials"),
        ("/docker-compose.yml", "credentials"),
        ("/config.json", "credentials"),
        ("/secrets.yaml", "credentials"),
        ("/id_rsa", "private-key"),
        ("/id_ed25519.pub", "private-key"),
        ("/server.pem", "private-key"),
        ("/a/site.key", "private-key"),
        ("/index.php", "php"),
        ("/a.php7", "php"),
        ("/x.phtml", "php"),
        ("/wp-login.php", "php"),
        ("/xmlrpc.php", "php"),
        ("/wp-admin/", "wordpress"),
        ("/wp-admin/admin-ajax.php", "php"),
        ("/wp-login", "wordpress"),
        ("/xmlrpc", "wordpress"),
        ("/wp-json/wp/v2/users", "wordpress"),
        ("/wp-includes/js/jquery.js", "wordpress"),
        ("/wordpress/", "wordpress"),
        ("/phpmyadmin/", "db-admin"),
        ("/adminer", "db-admin"),
        ("/cgi-bin/test", "cgi"),
        ("/login.aspx", "server-stack"),
        ("/actuator/env", "server-stack"),
        ("/manager/html", "server-stack"),
        ("/server-status", "server-files"),
        ("/vendor/phpunit/x", "exploit-path"),
        ("/shell", "exploit-path"),
        ("/c99.txt", "exploit-path"),
        ("/site.sql", "dump"),
        ("/backup.zip", "dump"),
        ("/etc/passwd", "system-file"),
        ("/windows/system32/x", "system-file"),
    ];
    for (path, expected) in cases {
        assert_eq!(id(path), Some(*expected), "{path}");
    }
}

#[test]
fn traversal_plain_encoded_and_null() {
    for path in [
        "/a/../b",
        "/a/%2e%2e/b",
        "/a/%252e%252e/b",
        "/a/..%5cb",
        "/x%00.png",
    ] {
        assert_eq!(id(path), Some("traversal"), "{path}");
    }
}

#[test]
fn encoded_and_mixed_case() {
    assert_eq!(id("/%2eenv"), Some("dotenv"));
    assert_eq!(id("/WP-Login.PHP"), Some("php"));
    assert_eq!(id("/a//b/.env"), Some("dotenv"));
    assert_eq!(id("/a\\.git\\config"), Some("vcs"));
}

#[test]
fn well_known_keeps_only_traversal() {
    assert_eq!(id("/.well-known/../etc/passwd"), Some("traversal"));
    assert_eq!(id("/.well-known/wp-login.php"), None);
    assert_eq!(id("/.well-known/oauth-authorization-server"), None);
}

#[test]
fn malformed_input() {
    assert_eq!(id("/%zz/.env"), Some("dotenv"));
    assert!(match_severe("not a url").is_none());
    assert_eq!(id(""), None);
}

/// Every route a Snapfzz host serves (Workers and the web app).
const ROUTES: &[&str] = &[
    "/",
    "/health",
    "/v1/feedback/eyJhbGciOi.abc.def",
    "/v1/feedback/tickets/fbk_1/messages",
    "/v1/admin/feedback/tickets",
    "/v1/admin/security/bans",
    "/v1/admin/security/events?ip=203.0.113.9",
    "/v1/auth/magic-link",
    "/v1/auth/verify",
    "/v1/auth/social/google/start",
    "/v1/auth/social/apple/callback?code=x&state=y",
    "/v1/auth/passkey/options",
    "/v1/passkeys/pk_1",
    "/v1/me",
    "/v1/keys/key_1/roll",
    "/v1/oauth/authorize-info",
    "/v1/connections/agt_1",
    "/oauth/register",
    "/oauth/token",
    "/oauth/revoke",
    "/.well-known/oauth-authorization-server",
    "/.well-known/oauth-protected-resource/mcp",
    "/mcp",
    "/v1/pricing",
    "/v1/pay/abc.def/checkout",
    "/v1/webhooks/polar",
    "/v1/admin/orders",
    "/v1/admin/payment-links",
    "/v1/billing/orders",
    "/v1/usage/summary",
    "/v1/logs/req_01J",
    "/v1/status",
    "/catalog",
    "/pricing",
    "/status",
    "/docs/api",
    "/docs/errors",
    "/blog/key-visual",
    "/legal/terms",
    "/app/keys",
    "/app/logs/req_01",
    "/account/security",
    "/signin?next=%2Fapp",
    "/auth/callback?token=x",
    "/auth/social/google",
    "/oauth/authorize?client_id=x",
    "/pay/abc.def",
    "/robots.txt",
    "/sitemap.xml",
    "/manifest.webmanifest",
    "/favicon.ico",
    "/brand/snapfzz-api.svg",
    "/_next/static/chunks/main-abc123.js",
    "/environment",
    "/docs/api/evm.tx.decode",
];

#[test]
fn snapfzz_routes_are_clean() {
    for path in ROUTES {
        assert_eq!(id(path), None, "{path}");
    }
}

#[test]
fn catalog_endpoints_and_docs_pages_are_clean() {
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/apis.json")).expect("catalog");
    let apis = catalog["apis"].as_array().expect("apis");
    assert!(apis.len() > 50);
    for api in apis {
        let endpoint = api["endpoint"].as_str().expect("endpoint");
        let path = endpoint.split_once(' ').map_or(endpoint, |(_, p)| p);
        let path = path.replace("{chain}", "evm");
        assert_eq!(id(&path), None, "{path}");
        let docs = format!("/docs/api/{}", api["id"].as_str().expect("id"));
        assert_eq!(id(&docs), None, "{docs}");
    }
    for def in snapfzz_shared_core::codes::ALL
        .iter()
        .chain(crate::errors::ALL)
    {
        let docs = format!("/docs/errors/{}", def.code);
        assert_eq!(id(&docs), None, "{docs}");
    }
}

#[test]
fn ids_are_unique() {
    let all: Vec<&str> = ids().collect();
    let set: std::collections::BTreeSet<&str> = all.iter().copied().collect();
    assert_eq!(set.len(), all.len());
}
