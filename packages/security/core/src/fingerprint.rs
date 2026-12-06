//! Client fingerprint for watch-event evidence and fingerprint bans (ADR-033,
//! ported from bagaofficial through th.legal). Scanners rotate addresses but
//! keep their tooling, and the tooling shows in the TLS handshake and the
//! header profile. Cloudflare puts the handshake digests on `request.cf`; the
//! header profile comes from the request.
//!
//! `browser_like` gates fingerprint bans: millions of real people share a
//! "Chrome on Android" fingerprint, so only non-browser tooling may ever be
//! banned by fingerprint. Browser-like clients can only be banned by address.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Handshake fields from `request.cf`. Empty strings when absent (local dev).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tls {
    pub version: String,
    pub cipher: String,
    pub client_ciphers_sha1: String,
    pub client_extensions_sha1: String,
    pub client_hello_length: String,
    pub http_protocol: String,
}

/// Where the request came from. Evidence only; never part of the fingerprint
/// id, so a tool that moves between clouds keeps its fingerprint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Network {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asn: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_organization: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    /// Hex of the first 16 bytes of SHA-256 over the components.
    pub fp: String,
    pub browser_like: bool,
    /// The components, kept as evidence so the admin shows why two addresses
    /// share a fingerprint. Profile headers only, never cookies or credentials.
    pub components: BTreeMap<String, String>,
}

/// Headers that characterise the client software.
pub const PROFILE_HEADERS: [&str; 11] = [
    "user-agent",
    "accept",
    "accept-language",
    "accept-encoding",
    "sec-ch-ua",
    "sec-ch-ua-mobile",
    "sec-ch-ua-platform",
    "sec-fetch-site",
    "sec-fetch-mode",
    "sec-fetch-dest",
    "upgrade-insecure-requests",
];

/// Libraries and scanners that announce themselves (matched lower-case).
const TOOL_UA: [&str; 33] = [
    "curl",
    "wget",
    "python-requests",
    "python-urllib",
    "aiohttp",
    "httpx",
    "go-http-client",
    "okhttp",
    "java/",
    "libwww",
    "perl",
    "ruby",
    "php/",
    "axios",
    "node-fetch",
    "undici",
    "zgrab",
    "masscan",
    "nmap",
    "nikto",
    "sqlmap",
    "nuclei",
    "wpscan",
    "dirbuster",
    "gobuster",
    "ffuf",
    "feroxbuster",
    "httpie",
    "scrapy",
    "headlesschrome",
    "phantomjs",
    "zmap",
    "censys",
];

/// A header by lower-case name.
pub fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

/// No user agent, or one that names a library or a scanner.
pub fn is_tool_user_agent(ua: Option<&str>) -> bool {
    match ua {
        None => true,
        Some(ua) => {
            let lower = ua.to_ascii_lowercase();
            TOOL_UA.iter().any(|t| lower.contains(t))
        }
    }
}

/// Browser-like: a `Mozilla/` user agent that names no tool, plus the
/// fetch-metadata or client-hint headers real browsers send. Spoofing this only
/// downgrades an attacker to address-only bans, never the reverse.
pub fn is_browser_like(headers: &[(String, String)]) -> bool {
    let ua = header(headers, "user-agent");
    if is_tool_user_agent(ua) || !ua.unwrap_or("").to_ascii_lowercase().contains("mozilla/") {
        return false;
    }
    header(headers, "sec-fetch-mode").is_some() || header(headers, "sec-ch-ua").is_some()
}

pub fn fingerprint(headers: &[(String, String)], tls: &Tls) -> Fingerprint {
    let mut components = BTreeMap::new();
    components.insert("tlsVersion".to_string(), tls.version.clone());
    components.insert("tlsCipher".to_string(), tls.cipher.clone());
    components.insert("tlsCiphers".to_string(), tls.client_ciphers_sha1.clone());
    components.insert(
        "tlsExtensions".to_string(),
        tls.client_extensions_sha1.clone(),
    );
    components.insert(
        "tlsHelloLength".to_string(),
        tls.client_hello_length.clone(),
    );
    components.insert("httpProtocol".to_string(), tls.http_protocol.clone());
    for name in PROFILE_HEADERS {
        let v: String = header(headers, name)
            .unwrap_or("")
            .chars()
            .take(256)
            .collect();
        components.insert(format!("h:{name}"), v);
    }
    let material = components
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");
    let digest = Sha256::digest(material.as_bytes());
    Fingerprint {
        fp: hex::encode(&digest[..16]),
        browser_like: is_browser_like(headers),
        components,
    }
}

/// Whether a string is a fingerprint id as [`fingerprint`] makes it.
pub fn is_fp(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    const CHROME: &[(&str, &str)] = &[
        ("user-agent", "Mozilla/5.0 (Windows NT 10.0) Chrome/126"),
        ("accept", "text/html"),
        ("sec-fetch-mode", "navigate"),
        ("sec-ch-ua", "\"Chrome\";v=\"126\""),
    ];

    #[test]
    fn stable_and_sensitive_to_tls_and_headers() {
        let tls = Tls {
            version: "TLSv1.3".into(),
            cipher: "X".into(),
            client_ciphers_sha1: "abc".into(),
            ..Tls::default()
        };
        let a = fingerprint(&h(CHROME), &tls);
        let b = fingerprint(&h(CHROME), &tls);
        assert_eq!(a.fp, b.fp);
        assert!(is_fp(&a.fp));
        let other_tls = Tls {
            client_ciphers_sha1: "zzz".into(),
            ..tls.clone()
        };
        assert_ne!(fingerprint(&h(CHROME), &other_tls).fp, a.fp);
        let mut other = h(CHROME);
        other[1].1 = "*/*".into();
        assert_ne!(fingerprint(&other, &tls).fp, a.fp);
    }

    /// The web guard (packages/web/lib/security/fingerprint.ts) must give the same
    /// id for the same request: tests/security.test.ts checks this value too.
    #[test]
    fn golden_matches_the_web_guard() {
        let tls = Tls {
            version: "TLSv1.3".into(),
            cipher: "AEAD-AES128-GCM-SHA256".into(),
            client_ciphers_sha1: "abc".into(),
            client_extensions_sha1: "def".into(),
            client_hello_length: "512".into(),
            http_protocol: "HTTP/2".into(),
        };
        let f = fingerprint(&h(&[("user-agent", "curl/8.4.0"), ("accept", "*/*")]), &tls);
        assert_eq!(f.fp, "1af341e7421008fdba95ee9e72976ffd");
        assert!(!f.browser_like);
    }

    #[test]
    fn never_holds_secret_headers() {
        let mut headers = h(CHROME);
        headers.push(("cookie".into(), "sid=1".into()));
        headers.push(("authorization".into(), "Bearer x".into()));
        let f = fingerprint(&headers, &Tls::default());
        let text = serde_json::to_string(&f.components).expect("json");
        assert!(!text.contains("sid=1") && !text.contains("Bearer"));
    }

    #[test]
    fn browser_like_needs_mozilla_fetch_metadata_and_no_tool() {
        assert!(is_browser_like(&h(CHROME)));
        assert!(!is_browser_like(&h(&[("user-agent", "curl/8.0")])));
        assert!(!is_browser_like(&h(&[
            ("user-agent", "Mozilla/5.0 python-requests/2"),
            ("sec-fetch-mode", "navigate")
        ])));
        assert!(!is_browser_like(&h(&[("user-agent", "Mozilla/5.0")])));
        assert!(is_tool_user_agent(None));
        assert!(!is_fp("xyz"));
    }
}
