//! OAuth 2.1 pieces for MCP apps and connected apps: scopes, redirect rules,
//! PKCE, token formats, client metadata, form parsing. Pure (agent-connect-oauth.md §3).

use crate::errors;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use snapfzz_shared_core::credits::MC_PER_CREDIT;
use snapfzz_shared_core::{ApiError, ErrorDef, ids};
use std::sync::OnceLock;

/// A scope the person can grant (console-api.md §3.1).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ScopeInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
}

pub const SCOPES: [ScopeInfo; 4] = [
    ScopeInfo {
        id: "apis",
        label: "Search and call APIs",
        description: "Find APIs and call them with your credits.",
    },
    ScopeInfo {
        id: "usage",
        label: "See usage and balance",
        description: "Read your calls, credits left and plan.",
    },
    ScopeInfo {
        id: "pay_links",
        label: "Create payment links",
        description: "Ask you to pay when credits run low. Payment always happens on your page.",
    },
    ScopeInfo {
        id: "console",
        label: "Manage your account from the Snapfzz CLI",
        description: "Read keys, usage, logs and billing. New keys, plan changes and other sensitive changes still need your approval on this site.",
    },
];

/// The first-party Snapfzz CLI (ADR-036). Built into identity, never registered
/// or fetched: it is a public client on the person's own machine, signing in
/// with PKCE through a loopback redirect on any port.
pub const CLI_CLIENT_ID: &str = "snapfzz-cli";
pub const CLI_CLIENT_NAME: &str = "Snapfzz CLI";
pub const CLI_REDIRECT_URI: &str = "http://127.0.0.1/callback";

/// `console` is only for the CLI client.
pub fn scopes_allowed(scopes: &[&str], client_id: &str) -> bool {
    !scopes.contains(&"console") || client_id == CLI_CLIENT_ID
}

/// Every scope string the server accepts, including the aliases.
pub const SCOPES_SUPPORTED: [&str; 6] = [
    "apis",
    "usage",
    "pay_links",
    "console",
    "mcp",
    "offline_access",
];

/// Turn a space-separated `scope` into granted scopes, in catalog order.
/// `mcp` means `apis`; `offline_access` is accepted and changes nothing (public
/// clients always get a refresh token). An empty request gets `apis`.
pub fn parse_scopes(raw: &str) -> Result<Vec<&'static str>, ApiError> {
    let mut granted = [false; 4];
    for s in raw.split_whitespace() {
        match s {
            "apis" | "mcp" => granted[0] = true,
            "usage" => granted[1] = true,
            "pay_links" => granted[2] = true,
            "console" => granted[3] = true,
            "offline_access" => {}
            other => {
                return Err(ApiError::new(
                    &errors::OAUTH_INVALID_SCOPE,
                    format!("Scope `{other}` is not supported."),
                )
                .with_field("scope"));
            }
        }
    }
    if !granted.iter().any(|g| *g) {
        granted[0] = true;
    }
    Ok(SCOPES
        .iter()
        .zip(granted)
        .filter_map(|(s, g)| g.then_some(s.id))
        .collect())
}

/// Stored scopes (`"apis usage"`) back to a list.
pub fn split_scopes(stored: &str) -> Vec<String> {
    stored.split_whitespace().map(str::to_string).collect()
}

/// The scopes in both lists, in the order of `a`. A token holds at most what its
/// connection holds now, so narrowing a connection narrows its older tokens too.
pub fn intersect_scopes(a: &str, b: &str) -> Vec<String> {
    let allowed: Vec<&str> = b.split_whitespace().collect();
    a.split_whitespace()
        .filter(|s| allowed.contains(s))
        .map(str::to_string)
        .collect()
}

/// A URL split into the parts the redirect rules need.
#[derive(Debug, PartialEq, Eq)]
pub struct Uri<'a> {
    pub scheme: &'a str,
    pub userinfo: bool,
    pub host: &'a str,
    pub port: Option<u16>,
    pub path: &'a str,
    pub fragment: bool,
}

pub fn parse_uri(u: &str) -> Option<Uri<'_>> {
    let (scheme, rest) = u.split_once("://")?;
    if scheme.is_empty()
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+')
    {
        return None;
    }
    let (rest, fragment) = match rest.split_once('#') {
        Some((r, _)) => (r, true),
        None => (rest, false),
    };
    let rest = rest.split_once('?').map_or(rest, |(r, _)| r);
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((_, h)) => (true, h),
        None => (false, authority),
    };
    let (host, port) = if let Some(v6) = hostport.strip_prefix('[') {
        let (h, tail) = v6.split_once(']')?;
        let port = match tail.strip_prefix(':') {
            Some(p) => Some(p.parse().ok()?),
            None if tail.is_empty() => None,
            None => return None,
        };
        (&hostport[..h.len() + 2], port)
    } else {
        match hostport.rsplit_once(':') {
            Some((h, p)) => (h, Some(p.parse().ok()?)),
            None => (hostport, None),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some(Uri {
        scheme,
        userinfo,
        host,
        port,
        path,
        fragment,
    })
}

pub fn is_loopback_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// Printable ASCII without a backslash. Browsers and URL parsers read `\` as
/// `/` and drop tabs and newlines, so a URL with any of these can name another
/// host than the one our own split of the text finds.
fn plain_url_text(u: &str) -> bool {
    u.bytes().all(|b| (0x21..0x7f).contains(&b) && b != b'\\')
}

/// A registered or requested redirect must be https, or http on loopback, with
/// no fragment and no credentials.
pub fn check_redirect_syntax(uri: &str) -> Result<(), ApiError> {
    let bad = |m: &str| ApiError::new(&errors::OAUTH_INVALID_REDIRECT_URI, m.to_string());
    if uri.len() > 500 {
        return Err(bad("Redirect URI is too long."));
    }
    if !plain_url_text(uri) {
        return Err(bad(
            "Redirect URI may only use printable ASCII, without spaces or backslashes.",
        ));
    }
    let u = parse_uri(uri).ok_or_else(|| bad("Redirect URI is not a valid URL."))?;
    if u.userinfo || u.fragment {
        return Err(bad("Redirect URI must not have credentials or a fragment."));
    }
    match u.scheme {
        "https" => Ok(()),
        "http" if is_loopback_host(u.host) => Ok(()),
        _ => Err(bad("Redirect URI must be https, or http on localhost.")),
    }
}

/// Is `requested` one of the client's registered redirects? Exact match, except
/// that a loopback redirect may use any port and any path when the client
/// registered a loopback redirect (agent-connect-oauth.md §3.7).
pub fn redirect_allowed(registered: &[String], requested: &str) -> bool {
    if check_redirect_syntax(requested).is_err() {
        return false;
    }
    if registered.iter().any(|r| r == requested) {
        return true;
    }
    let Some(req) = parse_uri(requested) else {
        return false;
    };
    req.scheme == "http"
        && is_loopback_host(req.host)
        && registered
            .iter()
            .filter_map(|r| parse_uri(r))
            .any(|r| r.scheme == "http" && is_loopback_host(r.host))
}

/// Host shown on the consent screen.
pub fn redirect_host(uri: &str) -> String {
    parse_uri(uri).map_or_else(String::new, |u| u.host.to_string())
}

/// `base` with query parameters appended (percent-encoded).
pub fn with_query(base: &str, params: &[(&str, &str)]) -> String {
    let sep = if base.contains('?') { '&' } else { '?' };
    let q: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
        .collect();
    format!("{base}{sep}{}", q.join("&"))
}

pub fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.replace('+', " ").into_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `application/x-www-form-urlencoded` body (or query string) to pairs.
pub fn parse_form(body: &str) -> Option<Vec<(String, String)>> {
    body.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            Some((percent_decode(k)?, percent_decode(v)?))
        })
        .collect()
}

/// PKCE S256 challenge: `base64url(sha256(verifier))`.
pub fn pkce_challenge(verifier: &str) -> String {
    B64.encode(Sha256::digest(verifier.as_bytes()))
}

/// RFC 7636: the verifier is 43 to 128 characters of `[A-Za-z0-9-._~]`.
pub fn verify_pkce(challenge: &str, verifier: &str) -> bool {
    let ok = (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'));
    if !ok {
        return false;
    }
    let expected = pkce_challenge(verifier);
    expected.len() == challenge.len()
        && expected
            .bytes()
            .zip(challenge.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0
}

/// A challenge is the base64url of 32 bytes: 43 characters.
pub fn valid_challenge(c: &str) -> bool {
    c.len() == 43
        && c.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub const CODE_PREFIX: &str = "snapfzzc_";
pub const ACCESS_PREFIX: &str = "snapfzzo_";
pub const REFRESH_PREFIX: &str = "snapfzzr_";

/// One-time authorization code.
pub fn new_code(random: &[u8; 32]) -> String {
    format!("{CODE_PREFIX}{}", ids::base62(random))
}
/// OAuth access token. Same HMAC hashing as API keys (`key_hash`), so the
/// gateway caches both under `key:<hash>`.
pub fn new_access_token(random: &[u8; 32]) -> String {
    format!("{ACCESS_PREFIX}{}", ids::base62(random))
}
pub fn new_refresh_token(random: &[u8; 32]) -> String {
    format!("{REFRESH_PREFIX}{}", ids::base62(random))
}
pub fn is_access_token(t: &str) -> bool {
    t.strip_prefix(ACCESS_PREFIX)
        .is_some_and(|r| r.len() == 43 && r.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The RFC 6749 / 7591 error name for a registered OAuth code.
pub fn rfc_error(def: &ErrorDef) -> &'static str {
    match def.code {
        "identity.oauth_invalid_client" | "identity.oauth_client_unreachable" => "invalid_client",
        "identity.oauth_invalid_grant" => "invalid_grant",
        "identity.oauth_unsupported_grant_type" => "unsupported_grant_type",
        "identity.oauth_invalid_scope" => "invalid_scope",
        "identity.oauth_invalid_redirect_uri" => "invalid_redirect_uri",
        "identity.oauth_invalid_client_metadata" => "invalid_client_metadata",
        "identity.oauth_authorization_pending" => "authorization_pending",
        "identity.oauth_slow_down" => "slow_down",
        "identity.oauth_access_denied" => "access_denied",
        "identity.oauth_expired_token" => "expired_token",
        _ => "invalid_request",
    }
}

/// Body of an OAuth endpoint error: RFC shape plus our stable `code`.
pub fn oauth_error_body(e: &ApiError) -> Value {
    serde_json::json!({
        "error": rfc_error(e.def),
        "error_description": e.message,
        "code": e.code(),
        "docs": e.def.docs_url(),
    })
}

/// What we keep about a client, from DCR or a client metadata document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientMeta {
    pub name: String,
    pub redirect_uris: Vec<String>,
}

fn meta_err(m: impl Into<String>) -> ApiError {
    ApiError::new(&errors::OAUTH_INVALID_CLIENT_METADATA, m)
}

/// Validate registration or metadata JSON for a public client.
pub fn parse_client_metadata(doc: &Value) -> Result<ClientMeta, ApiError> {
    let uris: Vec<String> = doc
        .get("redirect_uris")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if uris.is_empty() || uris.len() > 10 {
        return Err(meta_err("`redirect_uris` needs 1 to 10 entries."));
    }
    for u in &uris {
        check_redirect_syntax(u)?;
    }
    if let Some(m) = doc
        .get("token_endpoint_auth_method")
        .and_then(Value::as_str)
        && m != "none"
    {
        return Err(meta_err(
            "Only public clients (`token_endpoint_auth_method: none`) are supported.",
        ));
    }
    if let Some(g) = doc.get("grant_types").and_then(Value::as_array)
        && g.iter()
            .any(|v| !matches!(v.as_str(), Some("authorization_code" | "refresh_token")))
    {
        return Err(meta_err(
            "`grant_types` may only be authorization_code and refresh_token.",
        ));
    }
    let name: String = doc
        .get("client_name")
        .and_then(Value::as_str)
        .map(|n| {
            n.chars()
                .filter(|c| !c.is_control())
                .take(80)
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Unnamed app".to_string());
    Ok(ClientMeta {
        name,
        redirect_uris: uris,
    })
}

/// A spent refresh token presented this long after it was used is treated as
/// stolen. Sooner than this, it is taken as a retry of a response that was lost.
pub const REUSE_GRACE_MS: i64 = 10_000;

/// Whether a rotated token (rotated at `rotated_at`) presented at `now` is a reuse.
pub fn is_reuse(rotated_at: i64, now: i64) -> bool {
    now - rotated_at > REUSE_GRACE_MS
}

/// Longest name a self-registered app may give itself.
pub const MAX_CLIENT_NAME_CHARS: usize = 60;

/// Names an unverified app may not use or imitate: ours, our providers, the AI
/// products agents run in, and words that claim authority. Compared after
/// [`squash`], so `Sn4pfzz`, `S n a p f z z` and `snapfzz-support` all match.
const RESERVED_WORDS: [&str; 22] = [
    "snapfzz",
    "anthropic",
    "claude",
    "openai",
    "chatgpt",
    "polar",
    "cloudflare",
    "stripe",
    "google",
    "microsoft",
    "github",
    "apple",
    "coinbase",
    "binance",
    "metamask",
    "official",
    "verified",
    "support",
    "security",
    "admin",
    "billing",
    "payment",
];

/// Lowercase, undo the usual look-alike digits and symbols, keep letters and digits.
pub fn squash(s: &str) -> String {
    s.chars()
        .filter_map(|c| {
            let c = c.to_ascii_lowercase();
            Some(match c {
                '0' => 'o',
                '1' | '!' | '|' => 'i',
                '3' => 'e',
                '4' | '@' => 'a',
                '5' | '$' => 's',
                '7' => 't',
                c if c.is_ascii_lowercase() => c,
                _ => return None,
            })
        })
        .collect()
}

/// `a.bc` inside a name: it reads as a web address.
fn looks_like_domain(name: &str) -> bool {
    let b = name.as_bytes();
    (1..b.len().saturating_sub(2)).any(|i| {
        b[i] == b'.'
            && b[i - 1].is_ascii_alphanumeric()
            && b[i + 1].is_ascii_alphabetic()
            && b[i + 2].is_ascii_alphabetic()
    })
}

/// Why a self-chosen app name is refused, or `None` when it is fine: at most
/// 60 characters, plain ASCII letters, digits, spaces and `- _ . ( ) + & '`,
/// no web addresses, no reserved or look-alike brand words. Non-ASCII is
/// refused because Cyrillic and Greek letters imitate Latin ones.
pub fn client_name_problem(name: &str) -> Option<&'static str> {
    let n = name.trim();
    if n.chars().count() < 2 || n.chars().count() > MAX_CLIENT_NAME_CHARS {
        return Some("`client_name` must be 2 to 60 characters.");
    }
    if !n.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')' | '+' | '&' | '\'')
    }) {
        return Some("`client_name` may only use letters, digits, spaces and - _ . ( ) + & '.");
    }
    let lower = n.to_ascii_lowercase();
    if lower.contains("www.") || lower.contains("http") || looks_like_domain(&lower) {
        return Some("`client_name` must not contain a web address.");
    }
    let squashed = squash(n);
    if RESERVED_WORDS.iter().any(|w| squashed.contains(w)) {
        return Some(
            "`client_name` must not use or imitate the name of Snapfzz or of another service.",
        );
    }
    None
}

/// The name of a self-registered (DCR) app, or `invalid_client_metadata`.
pub fn dcr_name(doc: &Value) -> Result<String, ApiError> {
    let Some(raw) = doc.get("client_name").and_then(Value::as_str) else {
        return Ok("Unnamed app".to_string());
    };
    match client_name_problem(raw) {
        Some(why) => Err(meta_err(why)),
        None => Ok(raw.trim().to_string()),
    }
}

/// The name shown for an app whose metadata document we fetched: its own name
/// when it passes the same rules, otherwise the host that serves it.
pub fn cimd_display_name(name: &str, client_id: &str) -> String {
    if client_name_problem(name).is_none() {
        return name.trim().to_string();
    }
    parse_uri(client_id).map_or_else(|| "Unnamed app".to_string(), |u| u.host.to_string())
}

/// A client metadata document must be a public https URL with a path and no
/// credentials; private and local hosts are refused (SSRF guard, FR-GW-10).
pub fn cimd_url_ok(url: &str) -> bool {
    let Some(u) = parse_uri(url) else {
        return false;
    };
    if url.len() > 300
        || !plain_url_text(url)
        || u.scheme != "https"
        || u.userinfo
        || u.fragment
        || u.port.is_some()
    {
        return false;
    }
    if u.path.len() < 2 || url.contains('?') {
        return false;
    }
    let h = u.host.to_ascii_lowercase();
    // A real DNS name only. Hex, octal, short and decimal IPv4 forms all read as
    // a name to a plain text check but as an address to the fetch.
    !(!is_dns_name(&h)
        || h.ends_with(".local")
        || h.ends_with(".internal")
        || h.ends_with(".localhost")
        || h == "localhost")
}

/// A public DNS name: two or more labels of letters, digits and inner hyphens,
/// ending in a letters-only top-level label (or a punycode one), never an IP.
fn is_dns_name(h: &str) -> bool {
    let labels: Vec<&str> = h.split('.').collect();
    let label_ok = |l: &&str| {
        (1..=63).contains(&l.len())
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    let tld = labels.last().copied().unwrap_or("");
    h.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(label_ok)
        && (tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic())
            || tld.starts_with("xn--"))
}

/// Metadata document for `client_id`: its own `client_id` field must equal the URL.
pub fn parse_cimd(client_id: &str, doc: &Value) -> Result<ClientMeta, ApiError> {
    if doc.get("client_id").and_then(Value::as_str) != Some(client_id) {
        return Err(meta_err(
            "`client_id` in the document must equal the document URL.",
        ));
    }
    parse_client_metadata(doc)
}

/// Millicredits in one USD cent, from `credit_reference_usd_cents` in
/// `packages/pricing/credit-tiers.json` (one credit is that many cents, ADR-029).
pub fn mc_per_usd_cent() -> i64 {
    static N: OnceLock<i64> = OnceLock::new();
    *N.get_or_init(|| {
        let v: Value = serde_json::from_str(include_str!("../../../pricing/credit-tiers.json"))
            .unwrap_or(Value::Null);
        let cents = v
            .get("credit_reference_usd_cents")
            .and_then(Value::as_i64)
            .filter(|c| *c > 0)
            .unwrap_or(1);
        (MC_PER_CREDIT / cents).max(1)
    })
}

/// A daily limit in USD cents as millicredits.
pub fn daily_limit_credits(usd_cents: i64) -> i64 {
    usd_cents.saturating_mul(mc_per_usd_cent())
}

/// USD cents spent for millicredits (rounded down).
pub fn credits_to_usd_cents(mc: i64) -> i64 {
    mc / mc_per_usd_cent()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn console_scope_only_for_cli() {
        assert_eq!(
            parse_scopes("apis usage console").unwrap(),
            vec!["apis", "usage", "console"]
        );
        assert!(scopes_allowed(&["apis", "console"], CLI_CLIENT_ID));
        assert!(!scopes_allowed(&["console"], "cli_abc"));
        assert!(scopes_allowed(&["apis"], "cli_abc"));
        assert!(redirect_allowed(
            &[CLI_REDIRECT_URI.into()],
            "http://127.0.0.1:53682/callback"
        ));
        assert!(!redirect_allowed(
            &[CLI_REDIRECT_URI.into()],
            "https://evil.example/callback"
        ));
    }

    #[test]
    fn scopes() {
        assert_eq!(parse_scopes("").unwrap(), vec!["apis"]);
        assert_eq!(parse_scopes("mcp offline_access").unwrap(), vec!["apis"]);
        assert_eq!(
            parse_scopes("pay_links usage apis").unwrap(),
            vec!["apis", "usage", "pay_links"]
        );
        assert_eq!(
            parse_scopes("admin").unwrap_err().code(),
            "identity.oauth_invalid_scope"
        );
    }

    #[test]
    fn a_token_never_holds_more_than_its_connection() {
        assert_eq!(
            intersect_scopes("apis usage pay_links", "apis"),
            vec!["apis"]
        );
        assert_eq!(intersect_scopes("apis", "apis usage"), vec!["apis"]);
        assert!(intersect_scopes("usage", "apis").is_empty());
        assert!(intersect_scopes("apis", "").is_empty());
    }

    #[test]
    fn redirects() {
        for ok in [
            "https://claude.ai/api/mcp/auth_callback",
            "http://127.0.0.1:33418/",
            "http://localhost/callback",
            "http://[::1]:8976/oauth/callback",
        ] {
            assert!(check_redirect_syntax(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://evil.com/cb",
            "ftp://x.com/",
            "https://a.com/cb#frag",
            "https://user:pw@a.com/cb",
            "javascript:alert(1)",
            "https:///cb",
            "http://127.0.0.1:99999/",
        ] {
            assert!(check_redirect_syntax(bad).is_err(), "{bad}");
        }
        let reg = vec![
            "https://claude.ai/cb".to_string(),
            "http://127.0.0.1/callback".to_string(),
        ];
        assert!(redirect_allowed(&reg, "https://claude.ai/cb"));
        assert!(!redirect_allowed(&reg, "https://claude.ai/other"));
        assert!(redirect_allowed(&reg, "http://127.0.0.1:5555/any/path"));
        assert!(redirect_allowed(&reg, "http://localhost:1/x"));
        assert!(!redirect_allowed(
            &["https://a.com/cb".into()],
            "http://127.0.0.1:5555/cb"
        ));
        assert_eq!(redirect_host("http://127.0.0.1:5555/cb"), "127.0.0.1");
    }

    #[test]
    fn pkce_rfc7636_vector() {
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let c = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(pkce_challenge(v), c);
        assert!(verify_pkce(c, v));
        assert!(!verify_pkce(c, "short"));
        assert!(!verify_pkce(c, &"a".repeat(43)));
        assert!(valid_challenge(c));
        assert!(!valid_challenge("x"));
    }

    #[test]
    fn forms_and_queries() {
        let f = parse_form(
            "grant_type=authorization_code&code=snapfzzc_x&redirect_uri=http%3A%2F%2F127.0.0.1%3A1%2Fcb&n=a+b",
        )
        .unwrap();
        assert_eq!(
            f[2],
            ("redirect_uri".into(), "http://127.0.0.1:1/cb".into())
        );
        assert_eq!(f[3].1, "a b");
        assert!(parse_form("a=%zz").is_none());
        assert_eq!(
            with_query("https://x.com/cb", &[("code", "a b"), ("state", "s&1")]),
            "https://x.com/cb?code=a%20b&state=s%261"
        );
        assert_eq!(
            with_query("https://x.com/cb?z=1", &[("a", "b")]),
            "https://x.com/cb?z=1&a=b"
        );
    }

    #[test]
    fn tokens() {
        let t = new_access_token(&[9u8; 32]);
        assert!(is_access_token(&t));
        assert!(!is_access_token("snapfzz_live_x"));
        assert!(new_code(&[1u8; 32]).starts_with("snapfzzc_"));
        assert!(new_refresh_token(&[1u8; 32]).starts_with("snapfzzr_"));
    }

    #[test]
    fn client_metadata() {
        let m = parse_client_metadata(&json!({
            "client_name": "  Claude\n", "redirect_uris": ["https://claude.ai/cb"],
            "token_endpoint_auth_method": "none", "grant_types": ["authorization_code", "refresh_token"]
        }))
        .unwrap();
        assert_eq!(m.name, "Claude");
        for bad in [
            json!({}),
            json!({ "redirect_uris": [] }),
            json!({ "redirect_uris": ["http://evil.com/"] }),
            json!({ "redirect_uris": ["https://a.com/"], "token_endpoint_auth_method": "client_secret_basic" }),
            json!({ "redirect_uris": ["https://a.com/"], "grant_types": ["password"] }),
        ] {
            assert!(parse_client_metadata(&bad).is_err(), "{bad}");
        }
        let id = "https://app.example.com/oauth/client.json";
        let doc = json!({ "client_id": id, "redirect_uris": ["https://app.example.com/cb"] });
        assert!(parse_cimd(id, &doc).is_ok());
        assert!(parse_cimd("https://other.example.com/x.json", &doc).is_err());
    }

    #[test]
    fn cimd_urls() {
        assert!(cimd_url_ok("https://app.example.com/client.json"));
        for bad in [
            "http://app.example.com/c.json",
            "https://localhost/c.json",
            "https://127.0.0.1/c.json",
            "https://10.0.0.1/c.json",
            "https://[::1]/c.json",
            "https://intranet/c.json",
            "https://a.internal/c.json",
            "https://app.example.com",
            "https://app.example.com:8443/c.json",
            "https://u:p@app.example.com/c.json",
            "https://app.example.com/c.json?x=1",
        ] {
            assert!(!cimd_url_ok(bad), "{bad}");
        }
    }

    /// Browsers (and the WHATWG URL parser the fetch uses) read `\` as `/` and
    /// accept hex, octal and short IPv4 forms, so a host check that only looks
    /// at the raw text can be walked around.
    #[test]
    fn cimd_urls_resist_parser_differentials() {
        for bad in [
            "https://127.0.0.1\\.evil.com/c.json",
            "https://localhost\\.evil.com/c.json",
            "https://169.254.169.254\\.evil.com/c.json",
            "https://0x7f.1/c.json",
            "https://0x7f.0.0.1/c.json",
            "https://0177.0.0.1/c.json",
            "https://127.1/c.json",
            "https://2130706433/c.json",
            "https://exa mple.com/c.json",
            "https://example.com./c.json",
            "https://-a.example.com/c.json",
            "https://a_b.example.com/c.json",
            "https://caf\u{e9}.example.com/c.json",
            "https://app.example.1/c.json",
            "https://app.example.com/c\n.json",
            "https://app.example.com/c.json\r",
        ] {
            assert!(!cimd_url_ok(bad), "{bad:?}");
        }
        assert!(cimd_url_ok("https://xn--caf-dma.example.com/c.json"));
        assert!(cimd_url_ok("https://a-b.example.co.uk/oauth/c.json"));
    }

    #[test]
    fn redirects_resist_parser_differentials() {
        for bad in [
            "https://good.com\\.evil.com/cb",
            "https://evil.com\\@good.com/cb",
            "https://good.com/cb\\..\\x",
            "https://good.com/c b",
            "https://good.com/c\tb",
            "https://good.com/c\nb",
            "https://good.com/caf\u{e9}",
            "http://localhost\\.evil.com/cb",
        ] {
            assert!(check_redirect_syntax(bad).is_err(), "{bad:?}");
            assert!(!redirect_allowed(&[bad.to_string()], bad), "{bad:?}");
        }
    }

    #[test]
    fn dcr_names_are_restricted() {
        for ok in [
            "Cursor Agent",
            "My Trading Bot v1.2",
            "agent-7 (beta)",
            "Acme & Co",
        ] {
            assert_eq!(client_name_problem(ok), None, "{ok}");
        }
        for bad in [
            "",
            "x",
            &"a".repeat(61),
            "Snapfzz",
            "snapfzz support",
            "Sn4pfzz Billing",
            "S n a p f z z",
            "Anthropic Claude Desktop",
            "Cl@ude",
            "Official Wallet",
            "Verified by Snapfzz",
            "https://evil.example/login",
            "evil.example.com",
            "go to www.evil.com",
            "snapfzz.com",
            "Snаpfzz",
            "Ｓnapfzz",
            "app\u{202e}gnp",
            "app\nname",
            "<b>app</b>",
            "Payments",
            "Admin Console",
        ] {
            assert!(client_name_problem(bad).is_some(), "{bad:?}");
        }
        assert!(dcr_name(&json!({ "client_name": "Snapfzz Support" })).is_err());
        assert_eq!(dcr_name(&json!({})).unwrap(), "Unnamed app");
        assert_eq!(
            dcr_name(&json!({ "client_name": " My App " })).unwrap(),
            "My App"
        );
    }

    #[test]
    fn fetched_metadata_names_fall_back_to_the_host() {
        let id = "https://app.example.com/client.json";
        assert_eq!(cimd_display_name("My App", id), "My App");
        assert_eq!(cimd_display_name("Snapfzz Official", id), "app.example.com");
        assert_eq!(cimd_display_name("https://x.io", id), "app.example.com");
    }

    #[test]
    fn refresh_reuse_has_a_short_grace_for_lost_responses() {
        assert!(!is_reuse(1_000, 1_000 + REUSE_GRACE_MS));
        assert!(is_reuse(1_000, 1_000 + REUSE_GRACE_MS + 1));
        assert!(!is_reuse(1_000, 900), "a clock step back is not a reuse");
    }

    #[test]
    fn limits() {
        assert_eq!(mc_per_usd_cent(), 1000);
        assert_eq!(daily_limit_credits(500), 500_000);
        assert_eq!(credits_to_usd_cents(2_999), 2);
    }

    #[test]
    fn rfc_names() {
        let e = ApiError::of(&errors::OAUTH_INVALID_GRANT);
        assert_eq!(oauth_error_body(&e)["error"], "invalid_grant");
        assert_eq!(rfc_error(&errors::OAUTH_INVALID_REQUEST), "invalid_request");
        for d in errors::ALL.iter().filter(|d| d.code.contains("oauth")) {
            assert!(!rfc_error(d).is_empty());
        }
    }
}
