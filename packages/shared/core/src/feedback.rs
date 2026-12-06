//! One-time feedback URLs (ADR-026). The gateway signs a token for every
//! response; the feedback Worker verifies it. Nothing is stored until an
//! agent submits.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

/// Tokens are valid for 7 days after the request.
pub const TTL_MS: i64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    /// The request this feedback is about; one submission per request.
    pub rid: String,
    /// Account, or empty for keyless calls.
    pub acc: String,
    /// API id, or empty when the request matched no API.
    pub api: String,
    /// Major version served, 0 if none.
    pub ver: u32,
    /// HTTP status returned.
    pub st: u16,
    /// Expiry, Unix ms.
    pub exp: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenError {
    Invalid,
    Expired,
}

fn mac(secret: &str, data: &str) -> Option<Vec<u8>> {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes()).ok()?;
    m.update(data.as_bytes());
    Some(m.finalize().into_bytes().to_vec())
}

/// `fb.<base64url(claims)>.<base64url(hmac)>`.
pub fn sign(secret: &str, c: &Claims) -> String {
    let payload = B64.encode(serde_json::to_vec(c).unwrap_or_default());
    let sig = mac(secret, &payload)
        .map(|m| B64.encode(m))
        .unwrap_or_default();
    format!("fb.{payload}.{sig}")
}

pub fn verify(secret: &str, token: &str, now_ms: i64) -> Result<Claims, TokenError> {
    if secret.is_empty() {
        return Err(TokenError::Invalid);
    }
    let rest = token.strip_prefix("fb.").ok_or(TokenError::Invalid)?;
    let (payload, sig) = rest.split_once('.').ok_or(TokenError::Invalid)?;
    let given = B64.decode(sig).map_err(|_| TokenError::Invalid)?;
    let expected = mac(secret, payload).ok_or(TokenError::Invalid)?;
    let same = given.len() == expected.len()
        && given
            .iter()
            .zip(&expected)
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0;
    if !same {
        return Err(TokenError::Invalid);
    }
    let c: Claims = serde_json::from_slice(&B64.decode(payload).map_err(|_| TokenError::Invalid)?)
        .map_err(|_| TokenError::Invalid)?;
    if c.exp <= now_ms {
        return Err(TokenError::Expired);
    }
    Ok(c)
}

/// Full URL for a token.
pub fn url(api_origin: &str, token: &str) -> String {
    format!("{}/v1/feedback/{token}", api_origin.trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims() -> Claims {
        Claims {
            rid: "req_1".into(),
            acc: "acc_1".into(),
            api: "evm.tx.decode".into(),
            ver: 1,
            st: 200,
            exp: 1000,
        }
    }

    #[test]
    fn roundtrip() {
        let t = sign("s", &claims());
        assert_eq!(verify("s", &t, 999), Ok(claims()));
        assert_eq!(verify("s", &t, 1000), Err(TokenError::Expired));
        assert_eq!(verify("x", &t, 1), Err(TokenError::Invalid));
        assert_eq!(
            verify("", &sign("", &claims()), 1),
            Err(TokenError::Invalid)
        );
        assert_eq!(verify("s", "fb.abc", 1), Err(TokenError::Invalid));
        assert!(url("https://api.x/", &t).starts_with("https://api.x/v1/feedback/fb."));
    }
}
