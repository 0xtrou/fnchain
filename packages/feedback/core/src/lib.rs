//! Feedback (ADR-026): one report per request, sent to a signed one-time URL.
//! Pure: the Worker supplies the secret, the clock and the database.

pub mod errors;
pub use snapfzz_shared_core::secrets;
pub mod tickets;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use snapfzz_shared_core::feedback::{self, Claims, TokenError};
use snapfzz_shared_core::{ApiError, time};

pub const DOMAIN: &str = "feedback";

/// Longest `message` and `expected`, in characters.
pub const MAX_TEXT: usize = 4_000;
/// Longest `agent` string, in characters.
pub const MAX_AGENT: usize = 100;

/// What the report is about. `idea` is the contract's name for `feature`; both
/// are accepted and stored as sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Bug,
    WrongResult,
    Docs,
    ErrorMessage,
    Feature,
    Idea,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Bug,
        Kind::WrongResult,
        Kind::Docs,
        Kind::ErrorMessage,
        Kind::Feature,
        Kind::Idea,
        Kind::Other,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Bug => "bug",
            Kind::WrongResult => "wrong_result",
            Kind::Docs => "docs",
            Kind::ErrorMessage => "error_message",
            Kind::Feature => "feature",
            Kind::Idea => "idea",
            Kind::Other => "other",
        }
    }
}

/// Body of `POST /v1/feedback/{token}`.
#[derive(Debug, Clone, Deserialize)]
pub struct Submission {
    pub kind: String,
    pub message: String,
    #[serde(default)]
    pub expected: Option<String>,
    #[serde(default)]
    pub agent: Option<String>,
}

/// A report ready to store: the validated body plus the token's claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReport {
    pub request_id: String,
    /// Empty for keyless calls.
    pub account_id: String,
    pub api_id: String,
    pub api_version: u32,
    pub status: u16,
    pub kind: Kind,
    pub message: String,
    pub expected: Option<String>,
    pub agent: Option<String>,
    pub created_at: i64,
}

fn token_error(e: TokenError) -> ApiError {
    match e {
        TokenError::Invalid => ApiError::of(&errors::INVALID_TOKEN),
        TokenError::Expired => ApiError::of(&errors::EXPIRED),
    }
}

/// Check the token from the URL: signature first, then expiry.
pub fn check_token(secret: &str, token: &str, now_ms: i64) -> Result<Claims, ApiError> {
    feedback::verify(secret, token, now_ms).map_err(token_error)
}

pub(crate) fn text(
    field: &str,
    raw: &str,
    max: usize,
    required: bool,
) -> Result<Option<String>, ApiError> {
    let t = raw.trim();
    if t.is_empty() {
        return if required {
            Err(ApiError::invalid(field, format!("`{field}` is required.")))
        } else {
            Ok(None)
        };
    }
    if t.chars().count() > max {
        return Err(ApiError::invalid(
            field,
            format!("`{field}` is at most {max} characters."),
        ));
    }
    if let Some(what) = secrets::detect(t) {
        return Err(ApiError::new(
            &errors::SECRET_DETECTED,
            format!("`{field}` looks like it holds a {what}. Nothing was saved."),
        )
        .with_field(field));
    }
    Ok(Some(t.to_string()))
}

fn kind(raw: &str) -> Result<Kind, ApiError> {
    Kind::ALL
        .into_iter()
        .find(|k| k.as_str() == raw)
        .ok_or_else(|| {
            let all: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
            ApiError::invalid("kind", format!("`kind` is one of: {}.", all.join(", ")))
        })
}

/// Everything that happens before the database: token, then body.
pub fn prepare(
    secret: &str,
    token: &str,
    body: &Submission,
    now_ms: i64,
) -> Result<NewReport, ApiError> {
    let c = check_token(secret, token, now_ms)?;
    let kind = kind(&body.kind)?;
    let message = text("message", &body.message, MAX_TEXT, true)?.unwrap_or_default();
    let expected = match &body.expected {
        Some(e) => text("expected", e, MAX_TEXT, false)?,
        None => None,
    };
    let agent = match &body.agent {
        Some(a) => text("agent", a, MAX_AGENT, false)?,
        None => None,
    };
    Ok(NewReport {
        request_id: c.rid,
        account_id: c.acc,
        api_id: c.api,
        api_version: c.ver,
        status: c.st,
        kind,
        message,
        expected,
        agent,
        created_at: now_ms,
    })
}

/// A stored report as the account sees it.
#[derive(Debug, Clone, Deserialize)]
pub struct ReportRow {
    pub id: String,
    pub request_id: String,
    pub account_id: Option<String>,
    pub api_id: Option<String>,
    pub api_version: i64,
    pub status: i64,
    pub kind: String,
    pub message: String,
    pub expected: Option<String>,
    pub agent: Option<String>,
    pub created_at: i64,
}

impl ReportRow {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "request_id": self.request_id,
            "api_id": self.api_id,
            "api_version": self.api_version,
            "status": self.status,
            "kind": self.kind,
            "message": self.message,
            "expected": self.expected,
            "agent": self.agent,
            "created_at": time::rfc3339(self.created_at),
        })
    }
}

/// Page size for report lists.
pub fn page_limit(raw: Option<&str>) -> i64 {
    raw.and_then(|r| r.parse::<i64>().ok())
        .unwrap_or(50)
        .clamp(1, 200)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims() -> Claims {
        Claims {
            rid: "req_1".into(),
            acc: "acc_1".into(),
            api: "evm.tx.batch".into(),
            ver: 2,
            st: 200,
            exp: 10_000,
        }
    }

    fn body(kind: &str, message: &str) -> Submission {
        Submission {
            kind: kind.into(),
            message: message.into(),
            expected: None,
            agent: None,
        }
    }

    #[test]
    fn registry_is_valid() {
        snapfzz_shared_core::error::check_registry(errors::ALL).unwrap();
        assert!(errors::ALL.iter().all(|e| e.code.starts_with("feedback.")));
    }

    #[test]
    fn stores_the_claims_with_the_body() {
        let t = feedback::sign("s", &claims());
        let mut b = body("wrong_result", "  chain id is 10, not 1  ");
        b.expected = Some("1".into());
        b.agent = Some("claude/1".into());
        let r = prepare("s", &t, &b, 5_000).unwrap();
        assert_eq!(r.request_id, "req_1");
        assert_eq!(
            (r.account_id.as_str(), r.api_id.as_str()),
            ("acc_1", "evm.tx.batch")
        );
        assert_eq!((r.api_version, r.status, r.created_at), (2, 200, 5_000));
        assert_eq!(r.message, "chain id is 10, not 1");
        assert_eq!(r.kind, Kind::WrongResult);
        assert_eq!(r.agent.as_deref(), Some("claude/1"));
    }

    #[test]
    fn token_errors() {
        let t = feedback::sign("s", &claims());
        let e = prepare("s", &t, &body("bug", "x"), 10_000).unwrap_err();
        assert_eq!(e.code(), "feedback.expired");
        assert_eq!(e.status(), 410);
        let e = prepare("other", &t, &body("bug", "x"), 1).unwrap_err();
        assert_eq!(e.code(), "feedback.invalid_token");
        let e = prepare("s", "fb.nope", &body("bug", "x"), 1).unwrap_err();
        assert_eq!(e.code(), "feedback.invalid_token");
    }

    #[test]
    fn body_rules() {
        let t = feedback::sign("s", &claims());
        let run = |b: Submission| prepare("s", &t, &b, 1).unwrap_err();
        let e = run(body("nope", "x"));
        assert_eq!(
            (e.code(), e.field.as_deref()),
            ("invalid_input", Some("kind"))
        );
        let e = run(body("bug", "   "));
        assert_eq!(e.field.as_deref(), Some("message"));
        let e = run(body("bug", &"a ".repeat(MAX_TEXT)));
        assert_eq!(e.code(), "invalid_input");
        let mut b = body("bug", "ok");
        b.agent = Some("x".repeat(MAX_AGENT + 1));
        assert_eq!(run(b).field.as_deref(), Some("agent"));
        for k in Kind::ALL {
            assert!(prepare("s", &t, &body(k.as_str(), "ok"), 1).is_ok());
        }
    }

    #[test]
    fn secrets_are_rejected_in_every_text_field() {
        let t = feedback::sign("s", &claims());
        let key = format!("snapfzz_live_{}", "Zz9".repeat(10));
        let e = prepare("s", &t, &body("bug", &format!("my key is {key}")), 1).unwrap_err();
        assert_eq!(e.code(), "feedback.secret_detected");
        assert_eq!(e.status(), 400);
        let mut b = body("bug", "fine");
        b.expected = Some(format!("use {key}"));
        let e = prepare("s", &t, &b, 1).unwrap_err();
        assert_eq!(
            (e.code(), e.field.as_deref()),
            ("feedback.secret_detected", Some("expected"))
        );
    }

    #[test]
    fn limits() {
        assert_eq!(page_limit(None), 50);
        assert_eq!(page_limit(Some("0")), 1);
        assert_eq!(page_limit(Some("9999")), 200);
        assert_eq!(page_limit(Some("x")), 50);
    }
}
