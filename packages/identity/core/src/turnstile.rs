//! Cloudflare Turnstile server-side check (siteverify). Pure: the request goes through a
//! [`Transport`], so tests run without a network.
//!
//! Fails closed: a missing, spent or wrong token is `identity.turnstile_failed`; a timeout,
//! a network error or a Cloudflare fault is `identity.turnstile_unavailable` (retryable).
//! Neither ever lets the request through.

use crate::errors::{TURNSTILE_FAILED, TURNSTILE_UNAVAILABLE};
use fnchain_shared_core::ApiError;
use serde::Deserialize;

pub const SITEVERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
/// The longest token Cloudflare issues.
pub const MAX_TOKEN_LEN: usize = 2048;
/// How long we wait for siteverify.
pub const TIMEOUT_MS: u64 = 5000;
/// The action the sign-in widget is rendered with.
pub const DEFAULT_ACTION: &str = "signin";

/// One POST of a form body to siteverify. Returns the status and body, or why it failed.
#[allow(async_fn_in_trait)]
pub trait Transport {
    async fn post_form(&self, url: &str, body: String) -> Result<(u16, String), ApiError>;
}

pub struct Config<'a> {
    pub secret: &'a str,
    /// Hostnames the widget may have been solved on.
    pub hostnames: &'a [String],
    /// The action the widget was rendered with; `None` skips the check (Cloudflare's test
    /// secret keys return no action).
    pub action: Option<&'a str>,
}

#[derive(Deserialize)]
struct Reply {
    success: bool,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default)]
    action: Option<String>,
    #[serde(default, rename = "error-codes")]
    error_codes: Vec<String>,
}

fn failed(message: &str) -> ApiError {
    ApiError::new(&TURNSTILE_FAILED, message)
}

fn unavailable() -> ApiError {
    ApiError::new(
        &TURNSTILE_UNAVAILABLE,
        "The security check could not be verified. Try again.",
    )
}

fn form_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The form body siteverify takes.
pub fn request_body(secret: &str, token: &str, remote_ip: Option<&str>) -> String {
    let mut body = format!(
        "secret={}&response={}",
        form_encode(secret),
        form_encode(token)
    );
    if let Some(ip) = remote_ip {
        body.push_str("&remoteip=");
        body.push_str(&form_encode(ip));
    }
    body
}

/// Allowed hostnames from a comma-separated setting; without one, the web app's own host.
pub fn hostnames(setting: Option<&str>, web_origin: &str) -> Vec<String> {
    let listed: Vec<String> = setting
        .unwrap_or_default()
        .split(',')
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect();
    if !listed.is_empty() {
        return listed;
    }
    let rest = web_origin.split_once("://").map_or(web_origin, |(_, r)| r);
    let host = rest.split(['/', ':', '?', '#']).next().unwrap_or_default();
    if host.is_empty() {
        Vec::new()
    } else {
        vec![host.to_ascii_lowercase()]
    }
}

/// The expected action: unset means the default, set but empty means no check.
pub fn action(setting: Option<&str>) -> Option<&str> {
    match setting.map(str::trim) {
        None => Some(DEFAULT_ACTION),
        Some("") => None,
        Some(a) => Some(a),
    }
}

/// Check one token. `Ok` only when Cloudflare says `success` and the hostname and action match.
pub async fn verify<T: Transport>(
    transport: &T,
    cfg: &Config<'_>,
    token: Option<&str>,
    remote_ip: Option<&str>,
) -> Result<(), ApiError> {
    let token = token.unwrap_or_default().trim();
    if token.is_empty() {
        return Err(failed("Complete the security check, then try again."));
    }
    if token.len() > MAX_TOKEN_LEN {
        return Err(failed("The security check is not valid. Reload the page."));
    }
    let body = request_body(cfg.secret, token, remote_ip);
    let (status, text) = transport
        .post_form(SITEVERIFY_URL, body)
        .await
        .map_err(|_| unavailable())?;
    if status != 200 {
        return Err(unavailable());
    }
    let reply: Reply = serde_json::from_str(&text).map_err(|_| unavailable())?;
    if !reply.success {
        let has = |c: &str| reply.error_codes.iter().any(|e| e == c);
        if has("internal-error") {
            return Err(unavailable());
        }
        // Our own setup is wrong: not the visitor's fault, and still never a pass.
        if has("missing-input-secret") || has("invalid-input-secret") || has("bad-request") {
            return Err(ApiError::internal("turnstile secret or request rejected"));
        }
        return Err(failed(
            "The security check failed or expired. Complete it again and retry.",
        ));
    }
    let host = reply.hostname.unwrap_or_default().to_ascii_lowercase();
    // `*` accepts any hostname: only for the local stack, whose test secret answers with a fixed
    // hostname of Cloudflare's choosing (scripts/dev.ts). A deployment lists its own hosts.
    let any = cfg.hostnames.iter().any(|h| h == "*");
    if host.is_empty() || !(any || cfg.hostnames.contains(&host)) {
        return Err(failed("The security check is not valid for this site."));
    }
    if let Some(want) = cfg.action
        && reply.action.as_deref() != Some(want)
    {
        return Err(failed("The security check is not valid for this action."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use std::cell::RefCell;

    struct Mock {
        reply: Result<(u16, String), &'static str>,
        seen: RefCell<Vec<String>>,
    }

    impl Mock {
        fn new(reply: Result<(u16, String), &'static str>) -> Self {
            Self {
                reply,
                seen: RefCell::new(Vec::new()),
            }
        }
        fn ok(json: &str) -> Self {
            Self::new(Ok((200, json.to_string())))
        }
    }

    impl Transport for Mock {
        async fn post_form(&self, url: &str, body: String) -> Result<(u16, String), ApiError> {
            self.seen.borrow_mut().push(format!("{url} {body}"));
            self.reply
                .clone()
                .map_err(|m| ApiError::upstream(m.to_string()))
        }
    }

    fn hosts() -> Vec<String> {
        vec!["platform.localhost".into(), "localhost".into()]
    }

    fn run(m: &Mock, token: Option<&str>, action: Option<&str>) -> Result<(), ApiError> {
        let h = hosts();
        let cfg = Config {
            secret: "s3cret",
            hostnames: &h,
            action,
        };
        block_on(verify(m, &cfg, token, Some("203.0.113.9")))
    }

    const OK: &str =
        r#"{"success":true,"hostname":"platform.localhost","action":"signin","error-codes":[]}"#;

    #[test]
    fn a_good_token_passes_and_sends_secret_token_and_ip() {
        let m = Mock::ok(OK);
        assert!(run(&m, Some("tok en"), Some("signin")).is_ok());
        let seen = m.seen.borrow();
        assert_eq!(
            seen[0],
            format!("{SITEVERIFY_URL} secret=s3cret&response=tok%20en&remoteip=203.0.113.9")
        );
    }

    #[test]
    fn a_missing_or_oversized_token_fails_without_calling_cloudflare() {
        let m = Mock::ok(OK);
        for t in [None, Some(""), Some("   ")] {
            assert_eq!(
                run(&m, t, None).unwrap_err().code(),
                "identity.turnstile_failed"
            );
        }
        let big = "a".repeat(MAX_TOKEN_LEN + 1);
        assert_eq!(
            run(&m, Some(&big), None).unwrap_err().code(),
            "identity.turnstile_failed"
        );
        assert!(m.seen.borrow().is_empty());
    }

    #[test]
    fn rejected_tokens_fail() {
        for codes in [
            r#"["invalid-input-response"]"#,
            r#"["timeout-or-duplicate"]"#,
            r#"["missing-input-response"]"#,
            "[]",
        ] {
            let m = Mock::ok(&format!(r#"{{"success":false,"error-codes":{codes}}}"#));
            let e = run(&m, Some("t"), None).unwrap_err();
            assert_eq!(e.code(), "identity.turnstile_failed", "{codes}");
            assert_eq!(e.status(), 400);
        }
    }

    #[test]
    fn a_cloudflare_fault_is_retryable_not_a_pass() {
        let m = Mock::ok(r#"{"success":false,"error-codes":["internal-error"]}"#);
        let e = run(&m, Some("t"), None).unwrap_err();
        assert_eq!(e.code(), "identity.turnstile_unavailable");
        assert!(TURNSTILE_UNAVAILABLE.retryable);
    }

    #[test]
    fn a_bad_secret_is_our_fault_and_still_refused() {
        for c in [
            "invalid-input-secret",
            "missing-input-secret",
            "bad-request",
        ] {
            let m = Mock::ok(&format!(r#"{{"success":false,"error-codes":["{c}"]}}"#));
            assert_eq!(run(&m, Some("t"), None).unwrap_err().code(), "internal");
        }
    }

    #[test]
    fn timeouts_network_errors_and_odd_replies_are_unavailable() {
        let cases = [
            Mock::new(Err("the remote host did not answer in time")),
            Mock::new(Err("connection reset")),
            Mock::new(Ok((502, "bad gateway".into()))),
            Mock::new(Ok((200, "<html>".into()))),
            Mock::new(Ok((200, String::new()))),
        ];
        for m in cases {
            assert_eq!(
                run(&m, Some("t"), None).unwrap_err().code(),
                "identity.turnstile_unavailable"
            );
        }
    }

    #[test]
    fn the_hostname_must_be_on_the_list() {
        for host in [r#""evil.invalid""#, r#""""#, "null"] {
            let m = Mock::ok(&format!(
                r#"{{"success":true,"hostname":{host},"action":"signin"}}"#
            ));
            assert_eq!(
                run(&m, Some("t"), Some("signin")).unwrap_err().code(),
                "identity.turnstile_failed",
                "{host}"
            );
        }
        let upper = r#"{"success":true,"hostname":"LOCALHOST","action":"signin"}"#;
        assert!(run(&Mock::ok(upper), Some("t"), Some("signin")).is_ok());
        let missing = r#"{"success":true,"action":"signin"}"#;
        assert!(run(&Mock::ok(missing), Some("t"), Some("signin")).is_err());
    }

    #[test]
    fn a_star_accepts_any_hostname_for_the_local_stack() {
        let star = vec!["*".to_string()];
        let cfg = Config {
            secret: "s3cret",
            hostnames: &star,
            action: None,
        };
        let m = Mock::ok(r#"{"success":true,"hostname":"any.host"}"#);
        assert!(block_on(verify(&m, &cfg, Some("t"), None)).is_ok());
    }

    #[test]
    fn the_action_is_checked_when_set() {
        let other = r#"{"success":true,"hostname":"localhost","action":"checkout"}"#;
        assert!(run(&Mock::ok(other), Some("t"), Some("signin")).is_err());
        let none = r#"{"success":true,"hostname":"localhost"}"#;
        assert!(run(&Mock::ok(none), Some("t"), Some("signin")).is_err());
        assert!(run(&Mock::ok(none), Some("t"), None).is_ok());
    }

    #[test]
    fn settings() {
        assert_eq!(action(None), Some("signin"));
        assert_eq!(action(Some("")), None);
        assert_eq!(action(Some(" login ")), Some("login"));
        assert_eq!(
            hostnames(Some("A.com, b.com,,"), "https://x.com"),
            vec!["a.com", "b.com"]
        );
        assert_eq!(
            hostnames(None, "https://platform.localhost/"),
            vec!["platform.localhost"]
        );
        assert_eq!(
            hostnames(Some(""), "http://127.0.0.1:3000"),
            vec!["127.0.0.1"]
        );
        assert!(hostnames(None, "").is_empty());
    }
}
