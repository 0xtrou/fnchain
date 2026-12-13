//! API key parsing and the key record the gateway reads from KV.

use fnchain_shared_core::event::Mode;
use fnchain_shared_core::{ApiError, codes};
use serde::{Deserialize, Serialize};

/// KV `KEYS` value at `key:<hash>`, written by identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyInfo {
    pub account_id: String,
    pub key_id: String,
    pub mode: Mode,
    pub revoked: bool,
    /// Scopes of an OAuth connection. `None` for an API key (all scopes) and
    /// for a cache entry written before scopes existed, which the gateway
    /// treats as stale for OAuth tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<Vec<String>>,
    /// The connection's daily spending limit in credits, `None` for no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_limit_credits: Option<i64>,
}

/// A well-formed key: `fnchain_live_` or `fnchain_test_` plus 43 base62 characters.
pub fn key_mode(key: &str) -> Option<Mode> {
    let (mode, rest) = match key.strip_prefix("fnchain_live_") {
        Some(r) => (Mode::Live, r),
        None => (Mode::Test, key.strip_prefix("fnchain_test_")?),
    };
    (rest.len() == 43 && rest.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(mode)
}

/// A well-formed OAuth access token: `fnchaino_` plus 43 base62 characters.
pub fn is_access_token(token: &str) -> bool {
    token
        .strip_prefix("fnchaino_")
        .is_some_and(|r| r.len() == 43 && r.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The key from an `Authorization` header. No header is `missing_key`;
/// anything that is not a well-formed key is `invalid_key`.
pub fn parse_authorization(header: Option<&str>) -> Result<(String, Mode), ApiError> {
    let h = header
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| ApiError::of(&codes::MISSING_KEY))?;
    let token = h
        .strip_prefix("Bearer ")
        .or_else(|| h.strip_prefix("bearer "))
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            ApiError::new(
                &codes::MISSING_KEY,
                "Send the key as `Authorization: Bearer fnchain_live_...`.",
            )
        })?;
    // OAuth access tokens (`fnchaino_`, issued for MCP apps) are always live; identity
    // resolves them like keys. The mode check in `accept` still applies.
    let mode = if is_access_token(token) {
        Mode::Live
    } else {
        key_mode(token).ok_or_else(|| ApiError::of(&codes::INVALID_KEY))?
    };
    Ok((token.to_string(), mode))
}

/// Hashes of credentials that identity said are unknown, kept for a short time
/// so a stream of bad keys costs one lookup each per window, not one per
/// request (M2). A credential's hash can only be here if that exact secret was
/// presented before it existed, which a random 43 character secret never is,
/// so a key created later is not affected. Only definite answers are stored,
/// never errors from identity being down.
#[derive(Debug, Default)]
pub struct NegativeCache {
    until: std::collections::HashMap<String, i64>,
}

impl NegativeCache {
    /// How long an unknown credential is remembered.
    pub const TTL_MS: i64 = 60_000;
    /// Most entries held; the cache is dropped when it fills, so a flood of
    /// random keys cannot grow memory.
    pub const CAP: usize = 4096;

    pub fn is_known_bad(&mut self, hash: &str, now_ms: i64) -> bool {
        match self.until.get(hash) {
            Some(t) if *t > now_ms => true,
            Some(_) => {
                self.until.remove(hash);
                false
            }
            None => false,
        }
    }

    pub fn remember(&mut self, hash: &str, now_ms: i64) {
        if self.until.len() >= Self::CAP {
            self.until.retain(|_, t| *t > now_ms);
            if self.until.len() >= Self::CAP {
                self.until.clear();
            }
        }
        self.until.insert(hash.to_string(), now_ms + Self::TTL_MS);
    }
}

impl KeyInfo {
    /// Whether the credential may use a scope. API keys may use all of them.
    pub fn allows(&self, scope: &str) -> bool {
        self.scopes
            .as_ref()
            .is_none_or(|s| s.iter().any(|x| x == scope))
    }

    /// A cached OAuth entry without scopes predates scope enforcement. It is
    /// refreshed from identity rather than trusted.
    pub fn is_stale_for(&self, token: &str) -> bool {
        is_access_token(token) && self.scopes.is_none()
    }

    /// Take out of an error body what the connection was not granted: the
    /// payment link needs `pay_links`, and the balance needs `usage`.
    pub fn redact_error(&self, body: &mut serde_json::Value) {
        let Some(e) = body.get_mut("error").and_then(|e| e.as_object_mut()) else {
            return;
        };
        if !self.allows("pay_links") {
            e.remove("pay_url");
        }
        if !self.allows("usage") {
            e.remove("credits_remaining");
        }
    }

    /// `forbidden_scope` unless the credential holds `scope`.
    pub fn require_scope(&self, scope: &str) -> Result<(), ApiError> {
        if self.allows(scope) {
            return Ok(());
        }
        Err(ApiError::new(
            &codes::FORBIDDEN_SCOPE,
            format!("This connection was not granted the `{scope}` scope."),
        )
        .with("scope", scope))
    }

    /// Check a record against the mode in the key's prefix. Revoked keys,
    /// and records whose mode disagrees with the prefix, are `invalid_key`.
    pub fn accept(self, prefix_mode: Mode) -> Result<KeyInfo, ApiError> {
        if self.revoked || self.mode != prefix_mode {
            return Err(ApiError::of(&codes::INVALID_KEY));
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(prefix: &str) -> String {
        format!("{prefix}{}", "a".repeat(43))
    }

    #[test]
    fn parses_keys() {
        let (k, m) =
            parse_authorization(Some(&format!("Bearer {}", key("fnchain_live_")))).unwrap();
        assert_eq!(m, Mode::Live);
        assert_eq!(k, key("fnchain_live_"));
        let (_, m) =
            parse_authorization(Some(&format!("bearer {}", key("fnchain_test_")))).unwrap();
        assert_eq!(m, Mode::Test);
        let (t, m) = parse_authorization(Some(&format!("Bearer {}", key("fnchaino_")))).unwrap();
        assert_eq!((t, m), (key("fnchaino_"), Mode::Live));
        assert!(parse_authorization(Some("Bearer fnchaino_short")).is_err());
    }

    #[test]
    fn missing_and_invalid() {
        for h in [None, Some(""), Some("   ")] {
            assert_eq!(parse_authorization(h).unwrap_err().code(), "missing_key");
        }
        assert_eq!(
            parse_authorization(Some("Basic abc")).unwrap_err().code(),
            "missing_key"
        );
        for bad in [
            "Bearer fnchain_live_short".to_string(),
            "Bearer sk_live_x".to_string(),
            format!("Bearer {}!", key("fnchain_live_")),
            format!("Bearer {}", key("fnchain_prod_")),
        ] {
            assert_eq!(
                parse_authorization(Some(&bad)).unwrap_err().code(),
                "invalid_key",
                "{bad}"
            );
        }
    }

    #[test]
    fn scopes_are_enforced_for_connections_only() {
        let mut info = KeyInfo {
            account_id: "acc".into(),
            key_id: "agt_1".into(),
            mode: Mode::Live,
            revoked: false,
            scopes: None,
            daily_limit_credits: None,
        };
        // An API key holds every scope.
        assert!(info.require_scope("apis").is_ok());
        assert!(info.require_scope("pay_links").is_ok());
        info.scopes = Some(vec!["usage".into()]);
        assert_eq!(
            info.require_scope("apis").unwrap_err().code(),
            "forbidden_scope"
        );
        assert!(info.require_scope("usage").is_ok());
        info.scopes = Some(vec![]);
        assert!(!info.allows("usage"));
    }

    #[test]
    fn errors_hide_what_the_connection_may_not_see() {
        let body = || {
            serde_json::json!({ "error": { "code": "insufficient_credits",
                "pay_url": "https://x/pay/t", "credits_remaining": 3, "credits_required": 9 } })
        };
        let mut info = KeyInfo {
            account_id: "acc".into(),
            key_id: "agt_1".into(),
            mode: Mode::Live,
            revoked: false,
            scopes: Some(vec!["apis".into()]),
            daily_limit_credits: None,
        };
        let mut b = body();
        info.redact_error(&mut b);
        assert!(b["error"].get("pay_url").is_none());
        assert!(b["error"].get("credits_remaining").is_none());
        assert_eq!(
            b["error"]["credits_required"], 9,
            "the price of the call stays"
        );
        info.scopes = Some(vec!["apis".into(), "usage".into(), "pay_links".into()]);
        let mut b = body();
        info.redact_error(&mut b);
        assert_eq!(b, body());
        info.scopes = None;
        let mut b = body();
        info.redact_error(&mut b);
        assert_eq!(b, body(), "API keys see everything");
    }

    #[test]
    fn oauth_entry_without_scopes_is_stale() {
        let info = KeyInfo {
            account_id: "acc".into(),
            key_id: "agt_1".into(),
            mode: Mode::Live,
            revoked: false,
            scopes: None,
            daily_limit_credits: None,
        };
        let tok = key("fnchaino_");
        assert!(info.is_stale_for(&tok));
        assert!(!info.is_stale_for(&key("fnchain_live_")));
        let old: KeyInfo = serde_json::from_str(
            r#"{"account_id":"a","key_id":"k","mode":"live","revoked":false}"#,
        )
        .unwrap();
        assert!(old.is_stale_for(&tok), "an old cache entry parses as stale");
    }

    #[test]
    fn negative_cache_remembers_briefly_and_is_bounded() {
        let mut c = NegativeCache::default();
        assert!(!c.is_known_bad("h", 0));
        c.remember("h", 1_000);
        assert!(c.is_known_bad("h", 1_000 + NegativeCache::TTL_MS - 1));
        assert!(
            !c.is_known_bad("h", 1_000 + NegativeCache::TTL_MS),
            "expires"
        );
        assert!(
            !c.is_known_bad("other", 1_000),
            "other hashes are unaffected"
        );
        for i in 0..(NegativeCache::CAP * 2) {
            c.remember(&format!("h{i}"), 5_000);
        }
        assert!(c.until.len() <= NegativeCache::CAP, "memory is bounded");
    }

    #[test]
    fn accept_checks_revoked_and_mode() {
        let info = |revoked, mode| KeyInfo {
            account_id: "acc".into(),
            key_id: "key".into(),
            mode,
            revoked,
            scopes: None,
            daily_limit_credits: None,
        };
        assert!(info(false, Mode::Live).accept(Mode::Live).is_ok());
        assert_eq!(
            info(true, Mode::Live)
                .accept(Mode::Live)
                .unwrap_err()
                .code(),
            "invalid_key"
        );
        assert_eq!(
            info(false, Mode::Test)
                .accept(Mode::Live)
                .unwrap_err()
                .code(),
            "invalid_key"
        );
    }
}
