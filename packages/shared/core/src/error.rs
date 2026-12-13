//! Errors: one registry of stable error codes, one error type, one JSON shape.
//!
//! Every error a client can see is declared with [`errors!`] in the crate that
//! raises it. The declaration is the documentation: `packages/docs` generates
//! the error knowledge base (`errors.json`, one page per code) from these
//! registries, and CI fails when the generated files differ from the code.
//!
//! Response shape (FR-GW-5, ADR-020):
//! ```json
//! { "error": { "type": "invalid_input", "code": "evm.invalid_hex", "message": "…",
//!   "field": "tx", "fix": "…", "docs": "/docs/errors/evm.invalid_hex",
//!   "retryable": false, "request_id": "req_…" } }
//! ```
//! `type` is the broad class and sets the HTTP status. `code` is the exact,
//! stable reason and the key of its knowledge-base page.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Path of the generated error knowledge base on the deployment's own site. Relative: Fnchain is
/// self-hosted, so the host is whatever the operator serves the web app on (ADR-054).
pub const ERROR_DOCS_BASE: &str = "/docs/errors/";

/// Broad error class. Sets the HTTP status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorType {
    InvalidInput,
    Unauthorized,
    InsufficientCredits,
    ForbiddenTier,
    Forbidden,
    NotFound,
    Gone,
    Conflict,
    RateLimited,
    JobFailed,
    UpstreamUnavailable,
    Internal,
}

impl ErrorType {
    pub const ALL: [ErrorType; 12] = [
        ErrorType::InvalidInput,
        ErrorType::Unauthorized,
        ErrorType::InsufficientCredits,
        ErrorType::ForbiddenTier,
        ErrorType::Forbidden,
        ErrorType::NotFound,
        ErrorType::Gone,
        ErrorType::Conflict,
        ErrorType::RateLimited,
        ErrorType::JobFailed,
        ErrorType::UpstreamUnavailable,
        ErrorType::Internal,
    ];

    pub fn status(self) -> u16 {
        match self {
            ErrorType::InvalidInput => 400,
            ErrorType::Unauthorized => 401,
            ErrorType::InsufficientCredits => 402,
            ErrorType::ForbiddenTier | ErrorType::Forbidden => 403,
            ErrorType::NotFound => 404,
            ErrorType::Gone => 410,
            ErrorType::Conflict => 409,
            ErrorType::RateLimited => 429,
            ErrorType::JobFailed | ErrorType::Internal => 500,
            ErrorType::UpstreamUnavailable => 503,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ErrorType::InvalidInput => "invalid_input",
            ErrorType::Unauthorized => "unauthorized",
            ErrorType::InsufficientCredits => "insufficient_credits",
            ErrorType::ForbiddenTier => "forbidden_tier",
            ErrorType::Forbidden => "forbidden",
            ErrorType::NotFound => "not_found",
            ErrorType::Gone => "gone",
            ErrorType::Conflict => "conflict",
            ErrorType::RateLimited => "rate_limited",
            ErrorType::JobFailed => "job_failed",
            ErrorType::UpstreamUnavailable => "upstream_unavailable",
            ErrorType::Internal => "internal",
        }
    }

    pub fn parse(s: &str) -> Option<ErrorType> {
        ErrorType::ALL.into_iter().find(|t| t.as_str() == s)
    }
}

/// A registered error code. Declared with [`errors!`]; never built by hand.
#[derive(Debug, PartialEq, Eq)]
pub struct ErrorDef {
    /// Stable code: `snake_case` for platform errors, `<domain>.<name>` for domain errors.
    pub code: &'static str,
    pub kind: ErrorType,
    /// One line, sentence case.
    pub title: &'static str,
    /// What happened and why. Shown in the knowledge base.
    pub description: &'static str,
    /// What the caller (often an agent) should do next.
    pub fix: &'static str,
    /// Whether the same request can succeed if retried unchanged.
    pub retryable: bool,
    /// Platform version that introduced the code.
    pub since: &'static str,
    /// HTTP status when it differs from the type's (`body_too_large` is 413); 0 means the type's.
    pub http_status: u16,
}

impl ErrorDef {
    pub fn status(&self) -> u16 {
        if self.http_status == 0 {
            self.kind.status()
        } else {
            self.http_status
        }
    }
    pub fn docs_url(&self) -> String {
        format!("{ERROR_DOCS_BASE}{}", self.code)
    }
}

/// Declare error codes and a registry `ALL` of them.
///
/// ```ignore
/// fnchain_shared_core::errors! {
///     /// Domain: evm
///     INVALID_HEX = "evm.invalid_hex", InvalidInput, retryable: false, since: "0.1.0",
///         title: "Input is not valid hex",
///         description: "A field that must be 0x-prefixed hex has other characters or an odd length.",
///         fix: "Send 0x-prefixed hex with an even number of digits.";
/// }
/// ```
#[macro_export]
macro_rules! errors {
    ($( $(#[$m:meta])* $name:ident = $code:literal, $kind:ident, retryable: $retry:literal, since: $since:literal,
        $(status: $status:literal,)? title: $title:literal, description: $desc:literal, fix: $fix:literal; )+) => {
        $(
            $(#[$m])*
            pub static $name: $crate::error::ErrorDef = $crate::error::ErrorDef {
                code: $code,
                kind: $crate::error::ErrorType::$kind,
                title: $title,
                description: $desc,
                fix: $fix,
                retryable: $retry,
                since: $since,
                http_status: 0 $(+ $status)?,
            };
        )+
        /// Every error code this crate can return, in declaration order.
        pub static ALL: &[&$crate::error::ErrorDef] = &[$(&$name),+];
    };
}

/// Platform error codes, shared by every Worker.
pub mod codes {
    crate::errors! {
        INVALID_JSON = "invalid_json", InvalidInput, retryable: false, since: "0.1.0",
            title: "Request body is not valid JSON",
            description: "The body could not be parsed as JSON, or it does not match the shape the endpoint expects.",
            fix: "Send a JSON object with Content-Type: application/json. See the API reference for the input schema.";
        INVALID_INPUT = "invalid_input", InvalidInput, retryable: false, since: "0.1.0",
            title: "Input is not valid",
            description: "A field is missing, has the wrong type, or has a value the API does not accept. The `field` property names it.",
            fix: "Fix the named field and send the request again. Failed calls cost no credits.";
        BODY_TOO_LARGE = "body_too_large", InvalidInput, retryable: false, since: "0.1.0", status: 413,
            title: "Request body is larger than 1 MB",
            description: "Synchronous APIs accept bodies up to 1 MB (FR-GW-9).",
            fix: "Send a smaller input, or use an upload for large inputs.";
        MISSING_KEY = "missing_key", Unauthorized, retryable: false, since: "0.1.0",
            title: "No API key was sent",
            description: "The request has no `Authorization: Bearer` header.",
            fix: "Send `Authorization: Bearer fnchain_live_...`. Create a key on the `/app/keys` page of the deployment's console; MCP clients can sign in with OAuth instead, and the CLI with `fnchain auth login`.";
        INVALID_KEY = "invalid_key", Unauthorized, retryable: false, since: "0.1.0",
            title: "API key is not valid",
            description: "The key is malformed, unknown, revoked or rolled.",
            fix: "Check the key, or create a new one on the `/app/keys` page of the deployment's console.";
        INVALID_SESSION = "invalid_session", Unauthorized, retryable: false, since: "0.1.0",
            title: "Session is not valid",
            description: "The dashboard session is missing, expired or signed out.",
            fix: "Sign in again.";
        INSUFFICIENT_CREDITS = "insufficient_credits", InsufficientCredits, retryable: false, since: "0.1.0",
            title: "Not enough credits",
            description: "The balance (plan credits, bonus and top-ups) does not cover this call. There is no overage: the call is refused and costs nothing. Test keys use the separate test balance.",
            fix: "Open `pay_url` to upgrade or top up in one step. Top-ups never expire. The next call succeeds once the payment is done.";
        FORBIDDEN_TIER = "forbidden_tier", ForbiddenTier, retryable: false, since: "0.1.0",
            title: "This plan cannot use this tier",
            description: "The API's compute tier is not in the plan's allowed tiers (FR-JOB-7). Test keys allow instant, light and document tiers.",
            fix: "Upgrade to PRO or MAX.";
        FORBIDDEN_BENEFIT = "forbidden_benefit", ForbiddenTier, retryable: false, since: "0.1.0",
            title: "Benefit needs a higher plan",
            description: "The benefit's `min_plan` is above the current plan (FR-BN-1).",
            fix: "Pick another benefit, or upgrade.";
        FORBIDDEN = "forbidden", Forbidden, retryable: false, since: "0.1.0",
            title: "Not allowed",
            description: "The caller is signed in but may not do this.",
            fix: "Check that you use the right account or key.";
        FORBIDDEN_SCOPE = "forbidden_scope", Forbidden, retryable: false, since: "0.1.0",
            title: "Connection lacks this scope",
            description: "The OAuth connection was approved without the scope this call needs: `apis` to call APIs, `usage` to see credit balances, `pay_links` to receive payment links.",
            fix: "Disconnect the app and connect it again, approving the scope.";
        INTERNAL_ONLY = "internal_only", Forbidden, retryable: false, since: "0.1.0",
            title: "Internal endpoint",
            description: "This endpoint only answers other Fnchain Workers (signed internal header).",
            fix: "Call the public API instead.";
        ROUTE_NOT_FOUND = "route_not_found", NotFound, retryable: false, since: "0.1.0",
            title: "No API at this path",
            description: "The method and path do not match any API in the catalog.",
            fix: "Find the API with `GET /v1/search?q=<words>` on the API host (no key needed), or check the path on the site's `/docs/api` page.";
        API_NOT_AVAILABLE = "api_not_available", NotFound, retryable: false, since: "0.1.0",
            title: "API is listed but not live yet",
            description: "The API is in the catalog but its implementation has not shipped.",
            fix: "Check the catalog for live APIs. No credits were charged.";
        LOCAL_TOOL = "local_tool", NotFound, retryable: false, since: "0.1.0",
            title: "This tool runs in the CLI",
            description: "The API is a local tool: it runs on your own machine through the Fnchain CLI and is free. It is not served over HTTP.",
            fix: "Install the CLI and run the command named in the API reference, for example `fnchain salt create2`. No credits were used.";
        API_VERSION_NOT_FOUND = "api_version_not_found", NotFound, retryable: false, since: "0.1.0",
            title: "No such version of this API",
            description: "The `Fnchain-Version` header (or MCP `version`) names a major version this API does not have.",
            fix: "Remove the header to get the default version, or pick a live major from the API reference.";
        API_VERSION_SUNSET = "api_version_sunset", Gone, retryable: false, since: "0.1.0",
            title: "This version of the API has been retired",
            description: "The major version you pinned passed its sunset date (ADR-025). Deprecated versions announce it in the Sunset header.",
            fix: "Move to a live major version. The API reference lists each version's changes.";
        INVALID_VERSION = "invalid_version", InvalidInput, retryable: false, since: "0.1.0",
            title: "Version header is not valid",
            description: "`Fnchain-Version` must be a major version number such as `2` or `2.0.0`.",
            fix: "Send a whole number, or leave the header out.";
        NOT_FOUND = "not_found", NotFound, retryable: false, since: "0.1.0",
            title: "Resource not found",
            description: "The key, order, link or other resource does not exist or belongs to another account.",
            fix: "Check the id.";
        CONFLICT = "conflict", Conflict, retryable: false, since: "0.1.0",
            title: "Conflicts with the current state",
            description: "The request is valid but cannot be applied now, for example a second benefit change in one period.",
            fix: "Read the current state and try a different change.";
        NO_PULLS_LEFT = "no_pulls_left", Conflict, retryable: false, since: "0.1.0",
            title: "No draws left",
            description: "The account has no draws available in this period.",
            fix: "Draws come with each plan renewal.";
        NO_SUBSCRIPTION = "no_subscription", Conflict, retryable: false, since: "0.1.0",
            title: "No active plan",
            description: "This action needs an active LITE, PRO or MAX plan.",
            fix: "Choose a plan in Billing.";
        RATE_LIMITED = "rate_limited", RateLimited, retryable: true, since: "0.1.0",
            title: "Too many requests",
            description: "The account went over its plan's requests per second (FR-GW-7).",
            fix: "Wait for `Retry-After` seconds, then retry. The rate_x2 benefit doubles the limit.";
        UPSTREAM_UNAVAILABLE = "upstream_unavailable", UpstreamUnavailable, retryable: true, since: "0.1.0",
            title: "A service we depend on is not answering",
            description: "An RPC provider, payment provider or internal Worker failed or timed out.",
            fix: "Retry with backoff. Failed calls cost no credits.";
        JOB_FAILED = "job_failed", JobFailed, retryable: true, since: "0.1.0",
            title: "Job failed",
            description: "An asynchronous job did not finish. Its credits are refunded.",
            fix: "Retry the job. If it keeps failing, contact support with the request id.";
        INTERNAL = "internal", Internal, retryable: true, since: "0.1.0",
            title: "Internal error",
            description: "Something broke on our side. It is logged with the request id.",
            fix: "Retry. If it keeps failing, contact support with the request id.";
    }
}

/// What a client sees for an `internal` error.
pub const PUBLIC_INTERNAL: &str =
    "Something went wrong on our side. Retry, and quote the request id if it keeps failing.";
/// What a client sees for an `upstream_unavailable` error.
pub const PUBLIC_UPSTREAM: &str =
    "A service this call depends on did not answer. Retry in a moment.";

/// An error returned to a client.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{}: {message}", def.code)]
pub struct ApiError {
    pub def: &'static ErrorDef,
    pub message: String,
    pub field: Option<String>,
    /// Extra properties flattened into the `error` object (`pay_url`, `credits_required`, …).
    pub extra: Map<String, Value>,
}

impl ApiError {
    /// Error with the code's title as the message.
    pub fn of(def: &'static ErrorDef) -> Self {
        Self {
            def,
            message: def.title.to_string(),
            field: None,
            extra: Map::new(),
        }
    }
    /// Error with a specific message.
    pub fn new(def: &'static ErrorDef, message: impl Into<String>) -> Self {
        Self {
            def,
            message: message.into(),
            field: None,
            extra: Map::new(),
        }
    }
    /// `invalid_input` for a named field.
    pub fn invalid(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(&codes::INVALID_INPUT, message).with_field(field)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(&codes::INTERNAL, message)
    }
    pub fn upstream(message: impl Into<String>) -> Self {
        Self::new(&codes::UPSTREAM_UNAVAILABLE, message)
    }
    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.extra.insert(key.to_string(), value.into());
        self
    }
    pub fn code(&self) -> &'static str {
        self.def.code
    }

    /// `internal` and `upstream_unavailable` carry detail written for our logs:
    /// binding names, node errors, SQL text. Clients get a fixed message
    /// instead, and the detail is logged with the request id (M5).
    pub fn hides_detail(&self) -> bool {
        self.def.code == codes::INTERNAL.code || self.def.code == codes::UPSTREAM_UNAVAILABLE.code
    }

    /// The message a client may see.
    pub fn public_message(&self) -> &str {
        if self.def.code == codes::INTERNAL.code {
            PUBLIC_INTERNAL
        } else if self.def.code == codes::UPSTREAM_UNAVAILABLE.code {
            PUBLIC_UPSTREAM
        } else {
            &self.message
        }
    }
    pub fn kind(&self) -> ErrorType {
        self.def.kind
    }
    pub fn status(&self) -> u16 {
        self.def.status()
    }

    /// JSON body in the FR-GW-5 shape.
    pub fn to_json(&self, request_id: Option<&str>) -> Value {
        let mut e = Map::new();
        e.insert("type".into(), self.def.kind.as_str().into());
        e.insert("code".into(), self.def.code.into());
        e.insert("message".into(), self.public_message().into());
        if let Some(f) = &self.field {
            e.insert("field".into(), f.clone().into());
        }
        e.insert("fix".into(), self.def.fix.into());
        e.insert("docs".into(), self.def.docs_url().into());
        e.insert("retryable".into(), self.def.retryable.into());
        for (k, v) in &self.extra {
            e.insert(k.clone(), v.clone());
        }
        if let Some(r) = request_id {
            e.insert("request_id".into(), r.into());
        }
        let mut root = Map::new();
        root.insert("error".into(), Value::Object(e));
        Value::Object(root)
    }
}

/// An error body received from another Worker, kept as JSON so the gateway can
/// pass it through without knowing every domain's registry.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteError {
    pub status: u16,
    pub kind: ErrorType,
    pub code: String,
    pub body: Value,
}

impl RemoteError {
    pub fn parse(status: u16, body: Value) -> Option<Self> {
        let e = body.get("error")?;
        let kind = ErrorType::parse(e.get("type")?.as_str()?)?;
        let code = e.get("code")?.as_str()?.to_string();
        Some(RemoteError {
            status,
            kind,
            code,
            body,
        })
    }
    /// Set `request_id` on the body.
    pub fn with_request_id(mut self, request_id: &str) -> Self {
        if let Some(e) = self.body.get_mut("error").and_then(Value::as_object_mut) {
            e.insert("request_id".into(), request_id.into());
        }
        self
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        ApiError::new(&codes::INVALID_JSON, format!("Invalid JSON: {e}"))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Codes that were once returned and are gone. A code is never reused, so no
/// registry may declare one of these again.
/// - `spending_cap_reached`, `billing.invalid_cap`: overage and its cap were
///   removed (DEC-050).
pub const RETIRED_CODES: &[&str] = &["spending_cap_reached", "billing.invalid_cap"];

/// Checks a set of registries: codes are unique, well formed and not retired.
/// Used by tests and by the docs generator.
pub fn check_registry(all: &[&ErrorDef]) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for d in all {
        if !seen.insert(d.code) {
            return Err(format!("duplicate error code {}", d.code));
        }
        if RETIRED_CODES.contains(&d.code) {
            return Err(format!(
                "error code {} is retired and cannot be reused",
                d.code
            ));
        }
        let ok = !d.code.is_empty()
            && d.code
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
        if !ok {
            return Err(format!(
                "error code {} must be lowercase snake_case, dot-separated",
                d.code
            ));
        }
        if d.title.is_empty() || d.description.is_empty() || d.fix.is_empty() {
            return Err(format!(
                "error code {} needs a title, description and fix",
                d.code
            ));
        }
        if d.title.ends_with('.') {
            return Err(format!(
                "error code {}: title must not end with a period",
                d.code
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_matches_fr_gw_5() {
        let e = ApiError::invalid("tx", "Not hex.").with("credits_required", 5);
        let j = e.to_json(Some("req_1"));
        assert_eq!(j["error"]["type"], "invalid_input");
        assert_eq!(j["error"]["code"], "invalid_input");
        assert_eq!(j["error"]["field"], "tx");
        assert_eq!(j["error"]["request_id"], "req_1");
        assert_eq!(j["error"]["credits_required"], 5);
        assert_eq!(j["error"]["docs"], "/docs/errors/invalid_input");
        let back = RemoteError::parse(400, j).unwrap();
        assert_eq!(back.kind, ErrorType::InvalidInput);
        assert_eq!(back.code, "invalid_input");
    }

    #[test]
    fn internal_detail_never_reaches_the_client() {
        let e = ApiError::internal("d1: no such table: billing_order at /srv/x.rs:12");
        let j = e.to_json(Some("req_1"));
        assert_eq!(j["error"]["message"], PUBLIC_INTERNAL);
        assert!(!j.to_string().contains("billing_order"));
        assert!(e.hides_detail());
        let u = ApiError::upstream("evm node https://rpc.example/KEY answered 500");
        assert!(!u.to_json(None).to_string().contains("rpc.example"));
        assert_eq!(u.to_json(None)["error"]["message"], PUBLIC_UPSTREAM);
        // The message is kept on the value for the log.
        assert!(e.message.contains("billing_order"));
        // Other codes keep their message.
        let bad = ApiError::invalid("tx", "Not hex.");
        assert_eq!(bad.to_json(None)["error"]["message"], "Not hex.");
        assert!(!bad.hides_detail());
    }

    #[test]
    fn registry_is_valid() {
        check_registry(codes::ALL).unwrap();
        assert_eq!(codes::INSUFFICIENT_CREDITS.status(), 402);
        assert_eq!(codes::RATE_LIMITED.status(), 429);
        assert_eq!(codes::BODY_TOO_LARGE.status(), 413);
        assert_eq!(codes::BODY_TOO_LARGE.kind.as_str(), "invalid_input");
    }

    #[test]
    fn a_retired_code_cannot_come_back() {
        static OLD: ErrorDef = ErrorDef {
            code: "spending_cap_reached",
            ..codes::INSUFFICIENT_CREDITS
        };
        let e = check_registry(&[&OLD]).unwrap_err();
        assert!(e.contains("retired"), "{e}");
    }
}
