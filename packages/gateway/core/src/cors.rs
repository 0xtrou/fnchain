//! CORS for the public API. Keys travel in headers, never in cookies, so any
//! origin may call it.

pub const ALLOW_METHODS: &str = "GET, POST, DELETE, OPTIONS";
pub const ALLOW_HEADERS: &str =
    "Authorization, Content-Type, Fnchain-Version, Idempotency-Key, X-Request-Id, Mcp-Session-Id";
pub const EXPOSE_HEADERS: &str = "X-Request-Id, X-Api-Version, X-Credits-Used, X-Credits-Remaining, \
X-Feedback-Url, Deprecation, Sunset, Retry-After";
pub const MAX_AGE_S: &str = "86400";

/// Headers added to every response, preflight included.
pub fn headers() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Access-Control-Allow-Origin", "*"),
        ("Access-Control-Allow-Methods", ALLOW_METHODS),
        ("Access-Control-Allow-Headers", ALLOW_HEADERS),
        ("Access-Control-Expose-Headers", EXPOSE_HEADERS),
        ("Access-Control-Max-Age", MAX_AGE_S),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_every_platform_header() {
        for h in [
            "X-Request-Id",
            "X-Api-Version",
            "X-Credits-Used",
            "X-Credits-Remaining",
            "X-Feedback-Url",
            "Deprecation",
            "Sunset",
        ] {
            assert!(EXPOSE_HEADERS.contains(h), "{h}");
        }
        assert!(
            headers()
                .iter()
                .any(|(k, _)| *k == "Access-Control-Allow-Origin")
        );
    }
}
