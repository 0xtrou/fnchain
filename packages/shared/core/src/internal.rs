//! Signed header for Worker-to-Worker calls. Chain and platform Workers reject
//! requests without it, so they have no public surface (Phase 0 design §3).
//!
//! The signature covers the timestamp, the method, the path, the query string
//! and a SHA-256 of the body, so a captured header cannot be replayed with
//! another body or query inside the 60 second window.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

pub const HEADER: &str = "X-Snapfzz-Internal";
/// A signature older than this is rejected.
pub const MAX_SKEW_MS: i64 = 60_000;

/// What is signed: `ts \n METHOD \n path \n query \n hex(sha256(body))`.
/// `query` is the raw query string without the `?`.
fn message(ts: i64, method: &str, path: &str, query: &str, body: &[u8]) -> String {
    format!(
        "{ts}\n{}\n{path}\n{query}\n{}",
        method.to_ascii_uppercase(),
        hex::encode(Sha256::digest(body))
    )
}

fn mac(secret: &str, msg: &str) -> Option<String> {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    m.update(msg.as_bytes());
    Some(hex::encode(m.finalize().into_bytes()))
}

/// Split `/path?query` into its parts.
pub fn split_query(path_and_query: &str) -> (&str, &str) {
    path_and_query
        .split_once('?')
        .unwrap_or((path_and_query, ""))
}

/// `"<ts>.<hex hmac>"` over timestamp, method, path, query and body.
pub fn sign(
    secret: &str,
    now_ms: i64,
    method: &str,
    path: &str,
    query: &str,
    body: &[u8],
) -> String {
    format!(
        "{now_ms}.{}",
        mac(secret, &message(now_ms, method, path, query, body)).unwrap_or_default()
    )
}

/// Constant-time check of a header value.
pub fn verify(
    secret: &str,
    now_ms: i64,
    method: &str,
    path: &str,
    query: &str,
    body: &[u8],
    header: &str,
) -> bool {
    let Some((ts, sig)) = header.split_once('.') else {
        return false;
    };
    let Ok(ts) = ts.parse::<i64>() else {
        return false;
    };
    if (now_ms - ts).abs() > MAX_SKEW_MS || secret.is_empty() {
        return false;
    }
    let Some(expected) = mac(secret, &message(ts, method, path, query, body)) else {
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

    const P: &str = "/v1/evm/tx/decode";

    #[test]
    fn sign_verify() {
        let h = sign("s", 1000, "POST", P, "", b"{}");
        assert!(verify("s", 1500, "POST", P, "", b"{}", &h));
        assert!(!verify(
            "s",
            1500,
            "POST",
            "/v1/evm/tx/other",
            "",
            b"{}",
            &h
        ));
        assert!(!verify("x", 1500, "POST", P, "", b"{}", &h));
        assert!(!verify("s", 100_000, "POST", P, "", b"{}", &h));
        assert!(!verify(
            "",
            1000,
            "POST",
            "/",
            "",
            b"",
            &sign("", 1000, "POST", "/", "", b"")
        ));
    }

    #[test]
    fn body_and_query_are_covered() {
        let h = sign("s", 1000, "POST", P, "a=1", br#"{"x":1}"#);
        assert!(verify("s", 1000, "POST", P, "a=1", br#"{"x":1}"#, &h));
        assert!(
            !verify("s", 1000, "POST", P, "a=1", br#"{"x":2}"#, &h),
            "body changed"
        );
        assert!(
            !verify("s", 1000, "POST", P, "a=2", br#"{"x":1}"#, &h),
            "query changed"
        );
        assert!(
            !verify("s", 1000, "POST", P, "", br#"{"x":1}"#, &h),
            "query dropped"
        );
        assert!(
            !verify("s", 1000, "POST", P, "a=1", b"", &h),
            "body dropped"
        );
        assert!(
            !verify("s", 1000, "GET", P, "a=1", br#"{"x":1}"#, &h),
            "method changed"
        );
    }

    #[test]
    fn query_split() {
        assert_eq!(split_query("/a/b?x=1&y=2"), ("/a/b", "x=1&y=2"));
        assert_eq!(split_query("/a/b"), ("/a/b", ""));
        assert_eq!(split_query("/a?"), ("/a", ""));
    }

    /// A header made by another implementation: the dev stubs in TypeScript
    /// build the same string. If this changes, change them too.
    #[test]
    fn known_answer() {
        let h = sign("secret", 1_700_000_000_000, "post", "/p", "q=1", b"body");
        let msg = format!(
            "1700000000000\nPOST\n/p\nq=1\n{}",
            hex::encode(Sha256::digest(b"body"))
        );
        assert_eq!(h, format!("1700000000000.{}", mac("secret", &msg).unwrap()));
    }
}
