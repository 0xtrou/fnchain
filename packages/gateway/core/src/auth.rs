//! API key parsing and the key record the gateway reads from KV.

use serde::{Deserialize, Serialize};
use snapfzz_shared_core::event::Mode;
use snapfzz_shared_core::{ApiError, codes};

/// KV `KEYS` value at `key:<hash>`, written by identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyInfo {
    pub account_id: String,
    pub key_id: String,
    pub mode: Mode,
    pub revoked: bool,
}

/// A well-formed key: `snapfzz_live_` or `snapfzz_test_` plus 43 base62 characters.
pub fn key_mode(key: &str) -> Option<Mode> {
    let (mode, rest) = match key.strip_prefix("snapfzz_live_") {
        Some(r) => (Mode::Live, r),
        None => (Mode::Test, key.strip_prefix("snapfzz_test_")?),
    };
    (rest.len() == 43 && rest.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(mode)
}

/// A well-formed OAuth access token: `snapfzzo_` plus 43 base62 characters.
pub fn is_access_token(token: &str) -> bool {
    token
        .strip_prefix("snapfzzo_")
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
                "Send the key as `Authorization: Bearer snapfzz_live_...`.",
            )
        })?;
    // OAuth access tokens (`snapfzzo_`, issued for MCP apps) are always live; identity
    // resolves them like keys. The mode check in `accept` still applies.
    let mode = if is_access_token(token) {
        Mode::Live
    } else {
        key_mode(token).ok_or_else(|| ApiError::of(&codes::INVALID_KEY))?
    };
    Ok((token.to_string(), mode))
}

impl KeyInfo {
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
            parse_authorization(Some(&format!("Bearer {}", key("snapfzz_live_")))).unwrap();
        assert_eq!(m, Mode::Live);
        assert_eq!(k, key("snapfzz_live_"));
        let (_, m) =
            parse_authorization(Some(&format!("bearer {}", key("snapfzz_test_")))).unwrap();
        assert_eq!(m, Mode::Test);
        let (t, m) = parse_authorization(Some(&format!("Bearer {}", key("snapfzzo_")))).unwrap();
        assert_eq!((t, m), (key("snapfzzo_"), Mode::Live));
        assert!(parse_authorization(Some("Bearer snapfzzo_short")).is_err());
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
            "Bearer snapfzz_live_short".to_string(),
            "Bearer sk_live_x".to_string(),
            format!("Bearer {}!", key("snapfzz_live_")),
            format!("Bearer {}", key("snapfzz_prod_")),
        ] {
            assert_eq!(
                parse_authorization(Some(&bad)).unwrap_err().code(),
                "invalid_key",
                "{bad}"
            );
        }
    }

    #[test]
    fn accept_checks_revoked_and_mode() {
        let info = |revoked, mode| KeyInfo {
            account_id: "acc".into(),
            key_id: "key".into(),
            mode,
            revoked,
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
