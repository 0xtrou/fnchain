//! Signed header for Worker-to-Worker calls. Chain and platform Workers reject
//! requests without it, so they have no public surface (Phase 0 design §3).

use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const HEADER: &str = "X-Snapfzz-Internal";
/// A signature older than this is rejected.
pub const MAX_SKEW_MS: i64 = 60_000;

fn mac(secret: &str, ts: i64, method: &str, path: &str) -> Option<String> {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    m.update(format!("{ts}\n{method}\n{path}").as_bytes());
    Some(hex::encode(m.finalize().into_bytes()))
}

/// `"<ts>.<hex hmac>"` over timestamp, method and path.
pub fn sign(secret: &str, now_ms: i64, method: &str, path: &str) -> String {
    format!(
        "{now_ms}.{}",
        mac(secret, now_ms, method, path).unwrap_or_default()
    )
}

/// Constant-time check of a header value.
pub fn verify(secret: &str, now_ms: i64, method: &str, path: &str, header: &str) -> bool {
    let Some((ts, sig)) = header.split_once('.') else {
        return false;
    };
    let Ok(ts) = ts.parse::<i64>() else {
        return false;
    };
    if (now_ms - ts).abs() > MAX_SKEW_MS || secret.is_empty() {
        return false;
    }
    let Some(expected) = mac(secret, ts, method, path) else {
        return false;
    };
    expected.len() == sig.len()
        && expected
            .bytes()
            .zip(sig.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_verify() {
        let h = sign("s", 1000, "POST", "/v1/evm/tx/decode");
        assert!(verify("s", 1500, "POST", "/v1/evm/tx/decode", &h));
        assert!(!verify("s", 1500, "POST", "/v1/evm/tx/other", &h));
        assert!(!verify("x", 1500, "POST", "/v1/evm/tx/decode", &h));
        assert!(!verify("s", 100_000, "POST", "/v1/evm/tx/decode", &h));
        assert!(!verify("", 1000, "POST", "/", &sign("", 1000, "POST", "/")));
    }
}
