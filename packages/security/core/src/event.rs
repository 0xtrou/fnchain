//! Watch events: the only traffic the guard ever records (ADR-033). Built by
//! the guard on the edge, sent to the security Worker, stored in D1
//! `security_events`. Secrets never enter them: headers and the query string go
//! through the audit-log redaction (`fnchain_shared_core::exchange`), bodies
//! are never read, and the fingerprint holds profile headers only.

use crate::fingerprint::{Network, is_fp};
use crate::{Surface, burst, signatures};
use fnchain_shared_core::exchange;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A severe path signature.
    Severe,
    /// A per-address burst on a sensitive endpoint.
    Burst,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Severe => "severe",
            EventKind::Burst => "burst",
        }
    }
}

/// One suspicious request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityEvent {
    pub v: u32,
    /// `sev_` + random; the ingest is idempotent on it.
    pub id: String,
    /// Unix milliseconds.
    pub at: i64,
    pub surface: Surface,
    pub kind: EventKind,
    pub signature_id: String,
    pub signature_label: String,
    pub ip: String,
    pub fp: String,
    pub browser_like: bool,
    pub components: BTreeMap<String, String>,
    #[serde(default)]
    pub network: Network,
    /// Not browser-like and not cross-site: the admin may suggest a
    /// fingerprint ban. Never automatic.
    pub ban_candidate: bool,
    /// `Sec-Fetch-Site: cross-site`: another site made a browser send it.
    pub cross_site: bool,
    pub method: String,
    /// Path and query, redacted.
    pub path: String,
    /// Request headers that are safe to store.
    pub headers: BTreeMap<String, String>,
    /// The guard's answer: 403, 404 or 429.
    pub status: u16,
}

/// Most events one ingest call takes.
pub const MAX_BATCH: usize = 20;
const MAX_COMPONENTS: usize = 24;
const COMPONENT_CAP: usize = 256;

/// Query parameters whose values never reach an event, on top of the
/// audit-log rules: OAuth codes and states, one-time tokens and signatures.
fn secret_param(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "code"
            | "state"
            | "token"
            | "nonce"
            | "code_verifier"
            | "sig"
            | "signature"
            | "key"
            | "otp"
    )
}

/// Path and query as stored in an event.
pub fn redacted_path(path: &str, query: Option<&str>) -> String {
    let query = query.map(|q| {
        q.split('&')
            .map(|p| match p.split_once('=') {
                Some((k, _)) if secret_param(k) => format!("{k}=[redacted]"),
                _ => p.to_string(),
            })
            .collect::<Vec<_>>()
            .join("&")
    });
    exchange::path_with_query(path, query.as_deref())
}

/// Headers as stored in an event.
pub fn redacted_headers(headers: &[(String, String)]) -> BTreeMap<String, String> {
    exchange::headers(headers.iter().map(|(k, v)| (k.as_str(), v.as_str())))
}

fn known_signature(id: &str) -> bool {
    signatures::ids().any(|s| s == id) || burst::ALL.iter().any(|r| r.id == id)
}

fn short(s: &str, max: usize) -> bool {
    s.len() <= max
}

impl SecurityEvent {
    /// Checks an event that arrives at the ingest. A sender that is not a
    /// Fnchain Worker cannot reach it, but the shape is still checked so a bug
    /// cannot fill D1 with oversized rows.
    pub fn check(&self) -> Result<(), &'static str> {
        let id_ok = self.id.starts_with("sev_")
            && short(&self.id, 64)
            && self.id[4..].bytes().all(|b| b.is_ascii_alphanumeric());
        if self.v != 1 || !id_ok {
            return Err("id");
        }
        if !known_signature(&self.signature_id) || !short(&self.signature_label, 200) {
            return Err("signature");
        }
        if self.ip.is_empty() || !short(&self.ip, 64) {
            return Err("ip");
        }
        if !is_fp(&self.fp) {
            return Err("fp");
        }
        let comps_ok = self.components.len() <= MAX_COMPONENTS
            && self
                .components
                .iter()
                .all(|(k, v)| short(k, 64) && short(v, COMPONENT_CAP * 4));
        if !comps_ok {
            return Err("components");
        }
        let net = &self.network;
        let net_ok = [&net.as_organization, &net.country, &net.city, &net.colo]
            .iter()
            .all(|v| v.as_ref().is_none_or(|s| short(s, 200)));
        if !net_ok {
            return Err("network");
        }
        if !short(&self.method, exchange::METHOD_CAP) || !short(&self.path, exchange::PATH_CAP * 2)
        {
            return Err("request");
        }
        let headers_ok = self.headers.len() <= exchange::MAX_HEADERS
            && self.headers.iter().all(|(k, v)| {
                short(k, exchange::HEADER_NAME_CAP) && short(v, exchange::HEADER_VALUE_CAP * 2)
            });
        if !headers_ok {
            return Err("headers");
        }
        if !matches!(self.status, 403 | 404 | 429) {
            return Err("status");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_secrets_and_credentials_are_redacted() {
        let p = redacted_path(
            "/v1/auth/social/google/callback",
            Some("code=abc&state=xyz&next=%2Fapp"),
        );
        assert_eq!(
            p,
            "/v1/auth/social/google/callback?code=[redacted]&state=[redacted]&next=%2Fapp"
        );
        let p = redacted_path("/x", Some("private_key=0xabc"));
        assert!(!p.contains("0xabc"));
        let h = redacted_headers(&[
            ("Authorization".into(), "Bearer fnchain_live_x".into()),
            ("Cookie".into(), "sid=1".into()),
            ("CF-Connecting-IP".into(), "1.2.3.4".into()),
            ("User-Agent".into(), "curl/8".into()),
        ]);
        assert_eq!(h.len(), 1);
        assert_eq!(h.get("user-agent").map(String::as_str), Some("curl/8"));
    }
}
