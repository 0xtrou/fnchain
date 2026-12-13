//! Pay links (`pay_url`): short-lived signed tokens that let a person pay for
//! an upgrade or a top-up in one step, without signing in again. Nothing is
//! stored; the token carries what it is for.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

/// A pay link lasts 24 hours (Phase 0 design §9).
pub const TTL_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayClaims {
    /// Account the payment is for.
    pub acc: String,
    /// `upgrade` (a plan) or `topup` (prepaid credits).
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credits: Option<i64>,
    /// Expiry, Unix ms.
    pub exp: i64,
    /// Issued at, Unix ms. Two links made in the same call differ by this and `n`.
    pub iat: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayLinkError {
    Invalid,
    Expired,
}

/// Key for pay links, derived from the internal secret so no new secret is needed.
pub fn derive_key(internal_secret: &str) -> String {
    hex::encode(mac(internal_secret, "fnchain-pay-link-v1"))
}

fn mac(key: &str, data: &str) -> Vec<u8> {
    match <Hmac<Sha256> as Mac>::new_from_slice(key.as_bytes()) {
        Ok(mut m) => {
            m.update(data.as_bytes());
            m.finalize().into_bytes().to_vec()
        }
        Err(_) => Vec::new(),
    }
}

/// `ps_<base64url(claims)>.<base64url(hmac)>`.
pub fn sign(key: &str, c: &PayClaims) -> String {
    let payload = B64.encode(serde_json::to_vec(c).unwrap_or_default());
    format!("ps_{payload}.{}", B64.encode(mac(key, &payload)))
}

pub fn verify(key: &str, token: &str, now_ms: i64) -> Result<PayClaims, PayLinkError> {
    if key.is_empty() {
        return Err(PayLinkError::Invalid);
    }
    let rest = token.strip_prefix("ps_").ok_or(PayLinkError::Invalid)?;
    let (payload, sig) = rest.split_once('.').ok_or(PayLinkError::Invalid)?;
    let given = B64.decode(sig).map_err(|_| PayLinkError::Invalid)?;
    let expected = mac(key, payload);
    let same = !expected.is_empty()
        && given.len() == expected.len()
        && given
            .iter()
            .zip(&expected)
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0;
    if !same {
        return Err(PayLinkError::Invalid);
    }
    let bytes = B64.decode(payload).map_err(|_| PayLinkError::Invalid)?;
    let c: PayClaims = serde_json::from_slice(&bytes).map_err(|_| PayLinkError::Invalid)?;
    if c.exp <= now_ms {
        return Err(PayLinkError::Expired);
    }
    Ok(c)
}

/// `a***@b.com`: enough for the person to recognise the account.
pub fn email_hint(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) if !local.is_empty() => {
            let first: String = local.chars().take(1).collect();
            format!("{first}***@{domain}")
        }
        _ => "***".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims() -> PayClaims {
        PayClaims {
            acc: "acc_1".into(),
            kind: "topup".into(),
            plan: None,
            billing: None,
            credits: Some(5_000_000),
            exp: 1_000,
            iat: 0,
        }
    }

    #[test]
    fn roundtrip_expiry_and_tampering() {
        let key = derive_key("internal");
        let t = sign(&key, &claims());
        assert!(t.starts_with("ps_"));
        assert_eq!(verify(&key, &t, 999), Ok(claims()));
        assert_eq!(verify(&key, &t, 1_000), Err(PayLinkError::Expired));
        assert_eq!(
            verify(&derive_key("other"), &t, 1),
            Err(PayLinkError::Invalid)
        );
        assert_eq!(verify(&key, "ps_abc.def", 1), Err(PayLinkError::Invalid));
        assert_eq!(verify(&key, "nope", 1), Err(PayLinkError::Invalid));
        // Swapping the payload for another account breaks the signature.
        let mut other = claims();
        other.acc = "acc_2".into();
        let forged = sign(&key, &other);
        let (head, _) = t.rsplit_once('.').unwrap();
        let (_, forged_sig) = forged.rsplit_once('.').unwrap();
        assert_eq!(
            verify(&key, &format!("{head}.{forged_sig}"), 1),
            Err(PayLinkError::Invalid)
        );
        assert_eq!(verify("", &t, 1), Err(PayLinkError::Invalid));
    }

    #[test]
    fn hints() {
        assert_eq!(email_hint("alice@mail.localhost"), "a***@mail.localhost");
        assert_eq!(email_hint("nope"), "***");
    }
}
