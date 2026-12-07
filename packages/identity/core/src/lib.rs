//! Identity: who is calling. API keys for agents and apps, sessions for people.
//! Pure: randomness and time are passed in.

pub mod approvals;
pub mod cbor;
pub mod device;
pub mod errors;
pub mod free_grants;
#[cfg(target_arch = "wasm32")]
mod no_random;
pub mod oauth;
pub mod passkey;
pub mod social;
pub mod social_cookie;
pub mod turnstile;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use snapfzz_shared_core::event::Mode;
use snapfzz_shared_core::{ApiError, codes, ids};

#[cfg(test)]
mod next_tests {
    use super::safe_next;

    #[test]
    fn only_same_site_paths_pass() {
        assert_eq!(safe_next(None), "/app");
        assert_eq!(safe_next(Some("/app/keys?x=1#y")), "/app/keys?x=1#y");
        for bad in [
            "//evil.com",
            "/\\evil.com",
            "/\\/evil.com",
            "/app\\x",
            "/\t/evil.com",
            "/\n/evil.com",
            "/\r/evil.com",
            "/ /evil.com",
            "/\u{0}",
            "/\u{7f}",
            "/caf\u{e9}",
            "/\u{202e}",
            "https://evil.com",
            "javascript:alert(1)",
            "app",
            "",
        ] {
            assert_eq!(safe_next(Some(bad)), "/app", "{bad:?}");
        }
        assert_eq!(safe_next(Some(&format!("/{}", "a".repeat(200)))), "/app");
        assert_eq!(safe_next(Some(&format!("/{}", "a".repeat(199)))).len(), 200);
    }
}

/// Longest `next` path kept after sign-in.
pub const MAX_NEXT_LEN: usize = 200;

/// Where to send a person after sign-in: only a same-site path. Anything that a
/// browser could read as another site is replaced by `/app`: a second leading
/// slash, a backslash (browsers treat `/\` like `//`), control characters
/// (tabs and newlines are stripped by URL parsers, so `/\t/evil.com` becomes
/// `//evil.com`), and non-ASCII.
pub fn safe_next(next: Option<&str>) -> String {
    match next {
        Some(n)
            if n.starts_with('/')
                && !n.starts_with("//")
                && n.len() <= MAX_NEXT_LEN
                && n.bytes().all(|b| (0x21..0x7f).contains(&b) && b != b'\\') =>
        {
            n.to_string()
        }
        _ => "/app".into(),
    }
}

/// Visible prefix length shown in the dashboard (`snapfzz_live_AbC`).
pub const PREFIX_LEN: usize = 16;
/// Session lifetime: 12 hours. The web app checks `/v1/me` on every page, so
/// signing out takes effect at once there.
pub const SESSION_TTL_MS: i64 = 12 * 60 * 60 * 1000;
/// Magic links are valid for 15 minutes and work once.
pub const MAGIC_LINK_TTL_MS: i64 = 15 * 60 * 1000;

fn hmac_hex(secret: &str, data: &[u8]) -> String {
    match <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes()) {
        Ok(mut m) => {
            m.update(data);
            hex::encode(m.finalize().into_bytes())
        }
        Err(_) => String::new(),
    }
}

/// A new API key: `snapfzz_live_` or `snapfzz_test_` + 43 base62 chars (32 random bytes).
pub fn new_key(mode: Mode, random: &[u8; 32]) -> String {
    format!("snapfzz_{}_{}", mode.as_str(), ids::base62(random))
}

/// The mode of a well-formed key, or `None`.
pub fn key_mode(key: &str) -> Option<Mode> {
    let (mode, rest) = match key.strip_prefix("snapfzz_live_") {
        Some(r) => (Mode::Live, r),
        None => (Mode::Test, key.strip_prefix("snapfzz_test_")?),
    };
    (rest.len() == 43 && rest.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(mode)
}

/// `HMAC-SHA256(pepper, key)` as hex. Only this is stored.
pub fn key_hash(pepper: &str, key: &str) -> String {
    hmac_hex(pepper, key.as_bytes())
}

pub fn key_prefix(key: &str) -> String {
    key.chars().take(PREFIX_LEN).collect()
}

/// SHA-256 hex of a one-time token (magic links); tokens are never stored raw.
pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Normalized email, or `invalid_input` on `email`.
pub fn normalize_email(raw: &str) -> Result<String, ApiError> {
    let e = raw.trim().to_ascii_lowercase();
    let bad = || ApiError::invalid("email", "Enter a valid email address.");
    if e.len() > 254 || e.contains(char::is_whitespace) {
        return Err(bad());
    }
    let (local, domain) = e.split_once('@').ok_or_else(bad)?;
    if local.is_empty() || domain.len() < 3 || !domain.contains('.') || domain.contains('@') {
        return Err(bad());
    }
    if domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
        return Err(bad());
    }
    Ok(e)
}

/// `a***@b.com`, for pay links shown to a person who may not be signed in.
pub fn email_hint(email: &str) -> String {
    match email.split_once('@') {
        Some((l, d)) => format!("{}***@{}", l.chars().next().unwrap_or('*'), d),
        None => "***".into(),
    }
}

/// Claims inside a session token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Session id (row in `session`).
    pub sid: String,
    pub account_id: String,
    /// Expiry, Unix ms.
    pub exp: i64,
}

/// `snapfzzs.<base64url(claims)>.<hmac>`.
pub fn sign_session(secret: &str, s: &Session) -> String {
    let payload = B64.encode(serde_json::to_vec(s).unwrap_or_default());
    let sig = hmac_hex(secret, payload.as_bytes());
    format!("snapfzzs.{payload}.{sig}")
}

/// Verify signature and expiry. Any failure is `invalid_session`.
pub fn verify_session(secret: &str, token: &str, now_ms: i64) -> Result<Session, ApiError> {
    let bad = || ApiError::of(&codes::INVALID_SESSION);
    let rest = token.strip_prefix("snapfzzs.").ok_or_else(bad)?;
    let (payload, sig) = rest.split_once('.').ok_or_else(bad)?;
    let expected = hmac_hex(secret, payload.as_bytes());
    let same = expected.len() == sig.len()
        && expected
            .bytes()
            .zip(sig.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0;
    if !same || secret.is_empty() || expected.is_empty() {
        return Err(bad());
    }
    let bytes = B64.decode(payload).map_err(|_| bad())?;
    let s: Session = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    if s.exp <= now_ms {
        return Err(ApiError::new(
            &codes::INVALID_SESSION,
            "Session expired. Sign in again.",
        ));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        let k = new_key(Mode::Live, &[7u8; 32]);
        assert!(k.starts_with("snapfzz_live_"));
        assert_eq!(k.len(), 13 + 43);
        assert_eq!(key_mode(&k), Some(Mode::Live));
        assert_eq!(key_mode(&new_key(Mode::Test, &[1u8; 32])), Some(Mode::Test));
        assert_eq!(key_mode("snapfzz_live_short"), None);
        assert_eq!(key_mode("sk_live_whatever"), None);
        assert_ne!(key_hash("p1", &k), key_hash("p2", &k));
        assert_eq!(key_hash("p1", &k).len(), 64);
        assert_eq!(key_prefix(&k).len(), 16);
    }

    #[test]
    fn emails() {
        assert_eq!(normalize_email("  A@B.co ").unwrap(), "a@b.co");
        for bad in [
            "", "a", "a@b", "@b.co", "a@.co", "a@b..co", "a b@c.co", "a@b@c.co",
        ] {
            assert!(normalize_email(bad).is_err(), "{bad}");
        }
        assert_eq!(email_hint("alice@b.co"), "a***@b.co");
    }

    #[test]
    fn sessions() {
        let s = Session {
            sid: "ses_1".into(),
            account_id: "acc_1".into(),
            exp: 2000,
        };
        let t = sign_session("k", &s);
        assert_eq!(verify_session("k", &t, 1000).unwrap(), s);
        assert_eq!(
            verify_session("k", &t, 2000).unwrap_err().code(),
            "invalid_session"
        );
        assert!(verify_session("other", &t, 1000).is_err());
        assert!(verify_session("", &sign_session("", &s), 1000).is_err());
        let tampered = t.replacen("snapfzzs.e", "snapfzzs.f", 1);
        assert!(verify_session("k", &tampered, 1000).is_err());
    }
}
