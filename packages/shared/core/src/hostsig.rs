//! The signature of a Worker's request to the engine host on the VPS (ADR-045, ADR-047).
//!
//! It travels in the same `X-Snapfzz-Internal` header as the Worker-to-Worker signature
//! ([`crate::internal`]) with a `v2.` prefix: `v2.<ts>.<nonce>.<hex hmac>`. Over the v1 message it
//! adds a nonce and every header the host acts on ([`SIGNED_HEADERS`]), present or absent, so a
//! captured request can be neither altered (no header added, dropped or changed) nor sent again
//! (the host remembers each nonce for the whole window, `snapfzz_engine_host::replay`).
//!
//! The host also refuses a request that carries an `X-Snapfzz-*` header outside this list, or
//! one of these headers twice, so a header added later must be signed before the host can read it.

use crate::internal::{HEADER, MAX_SKEW_MS};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

/// The version tag at the start of the header value.
pub const PREFIX: &str = "v2";
/// Every request header the host reads to decide what to do, lower case. Each one is signed,
/// with its value or as absent. Add a header here before the host reads it.
pub const SIGNED_HEADERS: [&str; 4] = [
    "x-snapfzz-api-id",
    "x-snapfzz-api-version",
    "x-snapfzz-white-label",
    "x-request-id",
];
/// A nonce is 16 random bytes as lower-case hex.
pub const NONCE_LEN: usize = 32;

/// A nonce from 16 random bytes (the caller has the randomness; this crate has none).
pub fn nonce(random: [u8; 16]) -> String {
    hex::encode(random)
}

/// Why a request was refused. Logged by the host; the caller sees `internal_only`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Missing,
    Malformed,
    Stale,
    BadSignature,
    /// A signed header was sent more than once, or the signature header itself was.
    Duplicate(String),
    /// An `X-Snapfzz-*` header the signature does not cover.
    Unsigned(String),
}

impl Refused {
    pub fn reason(&self) -> String {
        match self {
            Refused::Missing => "missing".into(),
            Refused::Malformed => "malformed".into(),
            Refused::Stale => "stale".into(),
            Refused::BadSignature => "bad_signature".into(),
            Refused::Duplicate(h) => format!("duplicate:{h}"),
            Refused::Unsigned(h) => format!("unsigned:{h}"),
        }
    }
}

/// The parts of a v2 header value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts<'a> {
    pub ts: i64,
    pub nonce: &'a str,
    pub mac: &'a str,
}

/// Split `v2.<ts>.<nonce>.<hex>`; `None` for anything else, a v1 value included.
pub fn parse(value: &str) -> Option<Parts<'_>> {
    let rest = value.strip_prefix(PREFIX)?.strip_prefix('.')?;
    let mut it = rest.splitn(3, '.');
    let ts = it.next()?.parse::<i64>().ok()?;
    let nonce = it.next()?;
    let mac = it.next()?;
    let hex_ok = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    (nonce.len() == NONCE_LEN && hex_ok(nonce) && mac.len() == 64 && hex_ok(mac)).then_some(Parts {
        ts,
        nonce,
        mac,
    })
}

/// Whether the timestamp of a v2 value is inside the window. A cheap check made before the body
/// is read; it proves nothing about the signature.
pub fn fresh(value: &str, now_ms: i64) -> bool {
    parse(value.trim()).is_some_and(|p| (now_ms - p.ts).abs() <= MAX_SKEW_MS)
}

/// The value of a header, ignoring case: `Ok(None)` when absent, `Err` when sent twice.
fn one<'a>(headers: &'a [(String, String)], name: &str) -> Result<Option<&'a str>, Refused> {
    let mut found = headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str());
    let first = found.next();
    if found.next().is_some() {
        return Err(Refused::Duplicate(name.to_ascii_lowercase()));
    }
    Ok(first)
}

#[allow(clippy::too_many_arguments)]
fn message(
    ts: i64,
    nonce: &str,
    method: &str,
    path: &str,
    query: &str,
    signed: &[Option<&str>],
    body: &[u8],
) -> String {
    let mut m = format!(
        "snapfzz-host-v2\n{ts}\n{nonce}\n{}\n{path}\n{query}\n{}\n",
        method.to_ascii_uppercase(),
        hex::encode(Sha256::digest(body))
    );
    for (name, value) in SIGNED_HEADERS.iter().zip(signed) {
        match value {
            Some(v) => m.push_str(&format!("{name}={}\n", v.trim())),
            None => m.push_str(&format!("{name}\n")),
        }
    }
    m
}

fn mac(secret: &str, msg: &str) -> Option<String> {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    m.update(msg.as_bytes());
    Some(hex::encode(m.finalize().into_bytes()))
}

/// The `X-Snapfzz-Internal` value for a request to the host. `headers` are the headers the
/// Worker sends; those in [`SIGNED_HEADERS`] are signed (any letter case), the rest ignored.
/// `nonce` must be [`NONCE_LEN`] lower-case hex characters, fresh for every request.
#[allow(clippy::too_many_arguments)]
pub fn sign(
    secret: &str,
    now_ms: i64,
    nonce: &str,
    method: &str,
    path: &str,
    query: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> String {
    let signed: Vec<Option<&str>> = SIGNED_HEADERS
        .iter()
        .map(|n| {
            headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(n))
                .map(|(_, v)| *v)
        })
        .collect();
    let msg = message(now_ms, nonce, method, path, query, &signed, body);
    format!(
        "{PREFIX}.{now_ms}.{nonce}.{}",
        mac(secret, &msg).unwrap_or_default()
    )
}

/// A request as the host received it.
pub struct Incoming<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub headers: &'a [(String, String)],
}

/// Check the v2 signature of a request against the bytes it signed. On success the nonce and
/// timestamp come back, for the host's replay check.
pub fn verify<'a>(
    secret: &str,
    now_ms: i64,
    req: &Incoming<'a>,
    body: &[u8],
) -> Result<Parts<'a>, Refused> {
    let value = one(req.headers, HEADER)?.ok_or(Refused::Missing)?;
    let parts = parse(value.trim()).ok_or(Refused::Malformed)?;
    if let Some((k, _)) = req.headers.iter().find(|(k, _)| {
        let k = k.to_ascii_lowercase();
        k.starts_with("x-snapfzz-")
            && !k.eq_ignore_ascii_case(HEADER)
            && !SIGNED_HEADERS.contains(&k.as_str())
    }) {
        return Err(Refused::Unsigned(k.to_ascii_lowercase()));
    }
    let signed = SIGNED_HEADERS
        .iter()
        .map(|n| one(req.headers, n))
        .collect::<Result<Vec<_>, _>>()?;
    if (now_ms - parts.ts).abs() > MAX_SKEW_MS {
        return Err(Refused::Stale);
    }
    if secret.is_empty() {
        return Err(Refused::BadSignature);
    }
    let msg = message(
        parts.ts,
        parts.nonce,
        req.method,
        req.path,
        req.query,
        &signed,
        body,
    );
    let expected = mac(secret, &msg).ok_or(Refused::BadSignature)?;
    let same = expected.len() == parts.mac.len()
        && expected
            .bytes()
            .zip(parts.mac.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0;
    if same {
        Ok(parts)
    } else {
        Err(Refused::BadSignature)
    }
}

#[cfg(test)]
#[path = "hostsig_tests.rs"]
mod tests;
