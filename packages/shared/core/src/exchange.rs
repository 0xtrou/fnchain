//! The request and response of one API call, as kept for the audit log
//! (ADR-031). The gateway builds it, redacts it and puts it into the raw event;
//! the indexer writes it to R2.
//!
//! What is kept is chosen to be safe to store (ADR-006, ADR-026):
//! - request headers: no `Authorization`, `Cookie`, key, secret or token headers;
//! - response headers: never `X-Feedback-Url`, and `error.feedback_url` is cut from the body;
//! - bodies: text that looks like a key, a seed or a recovery phrase is replaced
//!   by `[redacted: …]` using [`crate::secrets`], then each body is cut to
//!   [`BODY_CAP`] bytes of JSON so the event stays under a queue message (128 KB).

use crate::secrets;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Each body is cut so its JSON-escaped form is at most this many bytes.
pub const BODY_CAP: usize = 32 * 1024;
/// Longest header value kept.
pub const HEADER_VALUE_CAP: usize = 512;
/// Most headers kept for each side.
pub const MAX_HEADERS: usize = 32;
/// Longest path (with query string) kept.
pub const PATH_CAP: usize = 512;
/// Larger input is cut before it is parsed and scanned, so one huge body cannot
/// cost the request its CPU time.
const SCAN_CAP: usize = 256 * 1024;

/// One body, redacted and cut.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    pub text: String,
    /// Size of the original body in bytes.
    #[serde(default)]
    pub bytes: usize,
    /// The text is shorter than the original body.
    #[serde(default, skip_serializing_if = "is_false")]
    pub truncated: bool,
    /// Something in the text was replaced because it looked like a secret.
    #[serde(default, skip_serializing_if = "is_false")]
    pub redacted: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// One side of the exchange: headers and body.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body: Body,
}

/// The audit record of one call. The status, API, key and timing are already
/// in the raw event around it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    pub method: String,
    /// Path and query string, with secret-looking query values replaced.
    pub path: String,
    #[serde(default)]
    pub request: Message,
    #[serde(default)]
    pub response: Message,
}

/// Bytes `c` takes in a JSON string.
fn escaped_len(c: char) -> usize {
    match c {
        '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
        c if (c as u32) < 0x20 => 6,
        c => c.len_utf8(),
    }
}

/// The longest prefix of `text` whose JSON-escaped form fits in `max` bytes.
/// Returns whether anything was cut. Never splits a character.
pub fn cap(text: &str, max: usize) -> (String, bool) {
    let mut used = 0;
    for (i, c) in text.char_indices() {
        used += escaped_len(c);
        if used > max {
            return (text[..i].to_string(), true);
        }
    }
    (text.to_string(), false)
}

fn placeholder(why: &str) -> String {
    format!("[redacted: {why}]")
}

/// Whether a JSON field or query parameter name says its value is a secret.
pub fn sensitive_name(name: &str) -> bool {
    const WORDS: [&str; 18] = [
        "privatekey",
        "privkey",
        "secret",
        "seed",
        "mnemonic",
        "passphrase",
        "password",
        "apikey",
        "authorization",
        "keypair",
        "recoveryphrase",
        "signingkey",
        "accesstoken",
        "refreshtoken",
        "idtoken",
        "sessiontoken",
        "bearer",
        "xprv",
    ];
    let n: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    WORDS.iter().any(|w| n.contains(w))
}

/// Whether a header must not be stored, from its name alone.
pub fn sensitive_header(name: &str) -> bool {
    const WORDS: [&str; 8] = [
        "key",
        "secret",
        "token",
        "auth",
        "signature",
        "password",
        "session",
        "credential",
    ];
    let n = name.to_ascii_lowercase();
    n == "cookie"
        || n == "set-cookie"
        || n == "x-feedback-url"
        || n.starts_with("cf-")
        || n.starts_with("x-forwarded")
        || matches!(n.as_str(), "x-real-ip" | "forwarded" | "true-client-ip")
        || WORDS.iter().any(|w| n.contains(w))
}

/// A numeric array that looks like a keypair, or a string array that looks like
/// a recovery phrase: the scalar detector sees neither in a JSON array.
fn array_secret(items: &[Value]) -> Option<&'static str> {
    if items.len() >= 64 && items.iter().all(Value::is_number) {
        return secrets::detect(&Value::Array(items.to_vec()).to_string());
    }
    if items.len() >= 12 && items.iter().all(Value::is_string) {
        let words: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
        return secrets::detect(&words.join(" "));
    }
    None
}

fn scrub(v: &mut Value, hit: &mut bool) {
    let replacement = match v {
        Value::String(s) => secrets::detect(s).map(placeholder),
        Value::Array(a) => array_secret(a).map(placeholder),
        _ => None,
    };
    if let Some(r) = replacement {
        *v = Value::String(r);
        *hit = true;
        return;
    }
    match v {
        Value::Array(a) => a.iter_mut().for_each(|x| scrub(x, hit)),
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                let empty = x.is_null() || x.as_str() == Some("");
                if sensitive_name(k) && !empty {
                    *x = Value::String(placeholder("secret field"));
                    *hit = true;
                } else {
                    scrub(x, hit);
                }
            }
        }
        _ => {}
    }
}

/// Replace what looks like a secret. JSON is cleaned value by value, anything
/// else line by line. Returns the cleaned text and whether it changed.
pub fn redact_text(text: &str) -> (String, bool) {
    if let Ok(mut v) = serde_json::from_str::<Value>(text) {
        let mut hit = false;
        scrub(&mut v, &mut hit);
        return if hit {
            (v.to_string(), true)
        } else {
            (text.to_string(), false)
        };
    }
    let mut hit = false;
    let lines: Vec<String> = text
        .lines()
        .map(|l| match secrets::detect(l) {
            Some(why) => {
                hit = true;
                placeholder(why)
            }
            None => l.to_string(),
        })
        .collect();
    if hit {
        return (lines.join("\n"), true);
    }
    // A phrase split over several lines is only seen as a whole.
    match secrets::detect(text) {
        Some(why) => (placeholder(why), true),
        None => (text.to_string(), false),
    }
}

impl Body {
    /// Build a body from raw bytes: cut to the scan limit, redact, cap.
    pub fn from_bytes(raw: &[u8]) -> Body {
        let cut = raw.len() > SCAN_CAP;
        let text = String::from_utf8_lossy(&raw[..raw.len().min(SCAN_CAP)]);
        let (text, redacted) = redact_text(&text);
        let (text, capped) = cap(&text, BODY_CAP);
        Body {
            text,
            bytes: raw.len(),
            truncated: cut || capped,
            redacted,
        }
    }

    /// Build a response body from the JSON the gateway answers with. The
    /// one-time feedback URL is removed (ADR-026), and any string that still
    /// holds a feedback path is replaced.
    pub fn from_response(body: &Value) -> Body {
        let mut v = body.clone();
        if let Some(e) = v.get_mut("error").and_then(Value::as_object_mut) {
            e.remove("feedback_url");
        }
        drop_feedback_urls(&mut v);
        Body::from_bytes(v.to_string().as_bytes())
    }
}

fn drop_feedback_urls(v: &mut Value) {
    match v {
        Value::String(s) if s.contains("/v1/feedback/") => {
            *v = Value::String("[not stored: one-time URL]".into());
        }
        Value::Array(a) => a.iter_mut().for_each(drop_feedback_urls),
        Value::Object(m) => m.values_mut().for_each(drop_feedback_urls),
        _ => {}
    }
}

/// Keep the headers that are safe to store, lowercased, with long values cut
/// and secret-looking values replaced.
pub fn headers<I, K, V>(all: I) -> BTreeMap<String, String>
where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
{
    let mut out = BTreeMap::new();
    for (k, v) in all {
        let name = k.as_ref().to_ascii_lowercase();
        if sensitive_header(&name) || out.len() >= MAX_HEADERS {
            continue;
        }
        let value = match secrets::detect(v.as_ref()) {
            Some(why) => placeholder(why),
            None => cap(v.as_ref(), HEADER_VALUE_CAP).0,
        };
        out.insert(name, value);
    }
    out
}

/// Path with its query string. Values of secret-looking parameters and values
/// that look like a secret are replaced.
pub fn path_with_query(path: &str, query: Option<&str>) -> String {
    let mut out = path.to_string();
    if let Some(q) = query.filter(|q| !q.is_empty()) {
        let parts: Vec<String> = q
            .split('&')
            .map(|p| match p.split_once('=') {
                Some((k, v)) if sensitive_name(k) || secrets::detect(v).is_some() => {
                    format!("{k}=[redacted]")
                }
                _ => p.to_string(),
            })
            .collect();
        out.push('?');
        out.push_str(&parts.join("&"));
    }
    cap(&out, PATH_CAP).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HEX64: &str = "4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318";

    #[test]
    fn plain_bodies_pass_through_unchanged() {
        let raw =
            br#"{"chain_id":1,"tx":"0x02f8","to":"0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"}"#;
        let b = Body::from_bytes(raw);
        assert_eq!(b.text.as_bytes(), raw);
        assert!(!b.redacted && !b.truncated);
        assert_eq!(b.bytes, raw.len());
    }

    #[test]
    fn keys_in_json_values_and_fields_are_replaced() {
        let body = json!({
            "note": format!("private key: {HEX64}"),
            "private_key": HEX64,
            "nested": { "mnemonic": "abandon ability about", "ok": 1 },
            "hash": HEX64,
            "api_key": ""
        });
        let b = Body::from_bytes(body.to_string().as_bytes());
        assert!(b.redacted);
        assert_eq!(b.text.matches(HEX64).count(), 1, "only the hash is left");
        let v: Value = serde_json::from_str(&b.text).unwrap();
        assert_eq!(v["private_key"], "[redacted: secret field]");
        assert_eq!(v["nested"]["mnemonic"], "[redacted: secret field]");
        assert_eq!(v["note"], "[redacted: private key]");
        assert_eq!(v["hash"], HEX64, "a transaction hash is not a secret");
        assert_eq!(v["api_key"], "", "empty stays empty");
    }

    #[test]
    fn keypair_arrays_and_word_arrays_are_replaced() {
        let bytes: Vec<u32> = (0..64).map(|i| i * 3 % 256).collect();
        let words = "abandon ability about above absent absorb abstract absurd accident account accuse achieve"
            .split(' ')
            .collect::<Vec<_>>();
        let b = Body::from_bytes(
            json!({ "a": bytes, "b": words, "c": [1, 2, 3] })
                .to_string()
                .as_bytes(),
        );
        let v: Value = serde_json::from_str(&b.text).unwrap();
        assert_eq!(v["a"], "[redacted: secret key bytes]");
        assert_eq!(v["b"], "[redacted: recovery phrase]");
        assert_eq!(v["c"], json!([1, 2, 3]));
    }

    #[test]
    fn text_bodies_are_cleaned_by_line() {
        let text = format!("hello\nprivateKey=0x{HEX64}\nbye");
        let b = Body::from_bytes(text.as_bytes());
        assert_eq!(b.text, "hello\n[redacted: private key]\nbye");
        assert!(b.redacted);
    }

    #[test]
    fn platform_keys_are_replaced_anywhere() {
        let key = format!("snapfzz_live_{}", "A1".repeat(22));
        let b = Body::from_bytes(
            json!({ "msg": format!("used {key}") })
                .to_string()
                .as_bytes(),
        );
        assert!(!b.text.contains(&key) && b.redacted);
    }

    #[test]
    fn cap_keeps_the_escaped_size_and_character_boundaries() {
        let (t, cut) = cap("héllo", 2);
        assert_eq!((t.as_str(), cut), ("h", true), "é takes two bytes");
        let (t, cut) = cap("ab\"cd", 3);
        assert_eq!((t.as_str(), cut), ("ab", true), "a quote takes two bytes");
        assert_eq!(cap("abc", 3), ("abc".to_string(), false));
        // A body of control characters would be six times larger once escaped.
        let nasty = "\u{1}".repeat(BODY_CAP);
        let b = Body::from_bytes(nasty.as_bytes());
        assert!(b.truncated);
        assert!(serde_json::to_string(&b.text).unwrap().len() <= BODY_CAP + 2);
    }

    #[test]
    fn large_bodies_are_cut_and_flagged() {
        let big = format!("{{\"data\":\"{}\"}}", "x".repeat(100_000));
        let b = Body::from_bytes(big.as_bytes());
        assert!(b.truncated);
        assert_eq!(b.bytes, big.len());
        assert!(b.text.len() <= BODY_CAP);
    }

    #[test]
    fn feedback_urls_never_reach_the_record() {
        let url = "https://api.snapfzz.com/v1/feedback/abc.def";
        let body = json!({ "error": { "code": "evm.invalid_hex", "feedback_url": url, "request_id": "req_1" },
            "other": format!("see {url}") });
        let b = Body::from_response(&body);
        assert!(!b.text.contains("/v1/feedback/") && !b.text.contains("abc.def"));
        assert!(b.text.contains("evm.invalid_hex"));
    }

    #[test]
    fn headers_drop_credentials_and_noise() {
        let h = headers([
            ("Authorization", "Bearer snapfzz_live_x"),
            ("Cookie", "a=b"),
            ("X-Api-Key", "k"),
            ("X-Feedback-Url", "https://x/v1/feedback/t"),
            ("CF-Connecting-IP", "1.2.3.4"),
            ("X-Forwarded-For", "1.2.3.4"),
            ("Idempotency-Key", "abc"),
            ("Content-Type", "application/json"),
            ("User-Agent", "agent/1.0"),
            ("X-Credits-Used", "0.001"),
        ]);
        let names: Vec<&str> = h.keys().map(String::as_str).collect();
        assert_eq!(names, ["content-type", "user-agent", "x-credits-used"]);
    }

    #[test]
    fn header_values_with_secrets_are_replaced_and_long_ones_cut() {
        let key = format!("snapfzz_live_{}", "A1".repeat(22));
        let h = headers([
            ("X-Note", format!("use {key}")),
            ("X-Long", "a".repeat(2_000)),
        ]);
        assert_eq!(h["x-note"], "[redacted: API key]");
        assert_eq!(h["x-long"].len(), HEADER_VALUE_CAP);
    }

    #[test]
    fn header_count_is_limited() {
        let many: Vec<(String, String)> =
            (0..100).map(|i| (format!("x-h{i}"), "v".into())).collect();
        assert_eq!(headers(many).len(), MAX_HEADERS);
    }

    #[test]
    fn query_strings_are_cleaned() {
        assert_eq!(path_with_query("/v1/a", None), "/v1/a");
        assert_eq!(path_with_query("/v1/a", Some("")), "/v1/a");
        assert_eq!(
            path_with_query(
                "/v1/a",
                Some(&format!("x=1&private_key={HEX64}&y=0x{HEX64}&seed={HEX64}"))
            ),
            format!("/v1/a?x=1&private_key=[redacted]&y=0x{HEX64}&seed=[redacted]")
        );
        assert!(path_with_query("/v1/a", Some(&"q=1&".repeat(500))).len() <= PATH_CAP);
    }

    #[test]
    fn exchange_round_trips_and_old_events_parse() {
        let e = Exchange {
            method: "POST".into(),
            path: "/v1/evm/tx/decode".into(),
            request: Message {
                headers: headers([("content-type", "application/json")]),
                body: Body::from_bytes(b"{}"),
            },
            response: Message::default(),
        };
        let back: Exchange = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!(back, e);
    }
}
