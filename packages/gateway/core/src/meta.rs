//! What the gateway adds to every response (internal-contracts §5): headers,
//! `error.feedback_url`, deprecation notices and the one-time feedback URL.

use fnchain_shared_core::catalog::{ApiVersion, VersionStatus};
use fnchain_shared_core::credits::credits_str;
use fnchain_shared_core::feedback::{self, Claims};
use fnchain_shared_core::time;
use serde_json::Value;

/// Platform headers for one response.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResponseMeta {
    pub request_id: String,
    /// `id@semver` of the version that answered; only on success.
    pub api_version: Option<String>,
    /// Millicredits; the headers carry credit strings (`0.001`, ADR-029).
    pub credits_used: i64,
    /// Millicredits. Unknown until the account has been reached.
    pub credits_remaining: Option<i64>,
    pub feedback_url: String,
    /// `Deprecation` and `Sunset` values for deprecated versions.
    pub deprecation: Option<(String, Option<String>)>,
}

impl ResponseMeta {
    pub fn headers(&self) -> Vec<(&'static str, String)> {
        let mut h = vec![
            ("X-Request-Id", self.request_id.clone()),
            ("X-Credits-Used", credits_str(self.credits_used)),
            ("X-Feedback-Url", self.feedback_url.clone()),
        ];
        if let Some(v) = &self.api_version {
            h.push(("X-Api-Version", v.clone()));
        }
        if let Some(r) = self.credits_remaining {
            h.push(("X-Credits-Remaining", credits_str(r)));
        }
        if let Some((deprecation, sunset)) = &self.deprecation {
            h.push(("Deprecation", deprecation.clone()));
            if let Some(s) = sunset {
                h.push(("Sunset", s.clone()));
            }
        }
        h
    }
}

fn date_ms(date: &str) -> Option<i64> {
    time::parse_rfc3339(&format!("{date}T00:00:00Z"))
}

/// IMF-fixdate (RFC 9110), e.g. `Sun, 06 Nov 1994 08:49:37 GMT`.
pub fn http_date(ms: i64) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = ms.div_euclid(86_400_000);
    let secs = ms.rem_euclid(86_400_000) / 1000;
    let (y, m, d) = time::civil_from_days(days);
    // 1970-01-01 was a Thursday.
    let wd = (days + 4).rem_euclid(7) as usize;
    format!(
        "{}, {d:02} {} {y:04} {:02}:{:02}:{:02} GMT",
        DAYS[wd],
        MONTHS[(m - 1) as usize],
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// `Deprecation` (RFC 9745, `@<unix seconds>`) and `Sunset` (HTTP date) for a
/// deprecated version. Other versions announce nothing.
pub fn deprecation(v: &ApiVersion) -> Option<(String, Option<String>)> {
    if v.status != VersionStatus::Deprecated {
        return None;
    }
    let dep = v
        .deprecated_at
        .as_deref()
        .and_then(date_ms)
        .map_or_else(|| "true".to_string(), |ms| format!("@{}", ms / 1000));
    let sunset = v.sunset_at.as_deref().and_then(date_ms).map(http_date);
    Some((dep, sunset))
}

/// Add `request_id` and `feedback_url` to an error body (ADR-026). Bodies that
/// are not in the error shape are left alone.
pub fn decorate_error(body: &mut Value, request_id: &str, feedback_url: &str) {
    if let Some(e) = body.get_mut("error").and_then(Value::as_object_mut) {
        e.insert("request_id".into(), request_id.into());
        e.insert("feedback_url".into(), feedback_url.into());
    }
}

/// Seconds to wait, from `error.retry_after_s`, for the `Retry-After` header.
pub fn retry_after(body: &Value) -> Option<i64> {
    body.pointer("/error/retry_after_s").and_then(Value::as_i64)
}

/// What the feedback token says about the request.
pub struct Subject<'a> {
    pub request_id: &'a str,
    pub account_id: &'a str,
    pub api_id: &'a str,
    pub api_version: u32,
    pub status: u16,
}

/// The one-time feedback URL for a response (ADR-026). Nothing is stored.
pub fn feedback_url(secret: &str, origin: &str, s: &Subject<'_>, now_ms: i64) -> String {
    let token = feedback::sign(
        secret,
        &Claims {
            rid: s.request_id.to_string(),
            acc: s.account_id.to_string(),
            api: s.api_id.to_string(),
            ver: s.api_version,
            st: s.status,
            exp: now_ms + feedback::TTL_MS,
        },
    );
    feedback::url(origin, &token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn version(status: VersionStatus, dep: Option<&str>, sunset: Option<&str>) -> ApiVersion {
        ApiVersion {
            major: 1,
            status,
            credit_tier: "instant".into(),
            released_at: "2026-01-01".into(),
            deprecated_at: dep.map(Into::into),
            sunset_at: sunset.map(Into::into),
            host: None,
        }
    }

    #[test]
    fn http_dates() {
        assert_eq!(http_date(784_111_777_000), "Sun, 06 Nov 1994 08:49:37 GMT");
        assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        let ms = date_ms("2027-01-01").unwrap();
        assert_eq!(http_date(ms), "Fri, 01 Jan 2027 00:00:00 GMT");
    }

    #[test]
    fn deprecated_versions_announce_themselves() {
        let v = version(
            VersionStatus::Deprecated,
            Some("2026-06-01"),
            Some("2027-01-01"),
        );
        let (dep, sunset) = deprecation(&v).unwrap();
        assert_eq!(dep, format!("@{}", date_ms("2026-06-01").unwrap() / 1000));
        assert_eq!(sunset.as_deref(), Some("Fri, 01 Jan 2027 00:00:00 GMT"));
        let v = version(VersionStatus::Deprecated, None, None);
        assert_eq!(deprecation(&v), Some(("true".into(), None)));
        assert_eq!(
            deprecation(&version(VersionStatus::Stable, None, None)),
            None
        );
        assert_eq!(deprecation(&version(VersionStatus::Beta, None, None)), None);
    }

    #[test]
    fn headers_follow_the_contract() {
        let meta = ResponseMeta {
            request_id: "req_1".into(),
            api_version: Some("evm.tx.batch@1.0.0".into()),
            credits_used: 1,
            credits_remaining: Some(2_999_995),
            feedback_url: "https://api/v1/feedback/fb.x".into(),
            deprecation: Some(("true".into(), Some("Fri, 01 Jan 2027 00:00:00 GMT".into()))),
        };
        let h = meta.headers();
        let get = |k: &str| h.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("X-Request-Id"), Some("req_1"));
        assert_eq!(get("X-Api-Version"), Some("evm.tx.batch@1.0.0"));
        assert_eq!(get("X-Credits-Used"), Some("0.001"));
        assert_eq!(get("X-Credits-Remaining"), Some("2999.995"));
        assert_eq!(get("Deprecation"), Some("true"));
        assert!(get("Sunset").is_some());
        let bare = ResponseMeta {
            request_id: "req_2".into(),
            feedback_url: "u".into(),
            ..Default::default()
        };
        let h = bare.headers();
        assert!(
            h.iter()
                .all(|(k, _)| *k != "X-Credits-Remaining" && *k != "X-Api-Version")
        );
        assert!(h.iter().any(|(k, v)| *k == "X-Credits-Used" && v == "0"));
    }

    #[test]
    fn error_bodies_get_request_id_and_feedback_url() {
        let mut b = json!({"error": {"code": "rate_limited", "retry_after_s": 3}});
        decorate_error(&mut b, "req_1", "https://x/fb");
        assert_eq!(b["error"]["feedback_url"], "https://x/fb");
        assert_eq!(b["error"]["request_id"], "req_1");
        assert_eq!(retry_after(&b), Some(3));
        let mut ok = json!({"result": 1});
        decorate_error(&mut ok, "req_1", "https://x/fb");
        assert_eq!(ok, json!({"result": 1}));
    }

    #[test]
    fn feedback_url_verifies_and_names_the_request() {
        let s = Subject {
            request_id: "req_9",
            account_id: "acc_1",
            api_id: "evm.tx.batch",
            api_version: 2,
            status: 200,
        };
        let url = feedback_url("secret", "https://api.x/", &s, 1_000);
        let token = url.strip_prefix("https://api.x/v1/feedback/").unwrap();
        let c = feedback::verify("secret", token, 2_000).unwrap();
        assert_eq!(
            (c.rid.as_str(), c.acc.as_str(), c.ver, c.st),
            ("req_9", "acc_1", 2, 200)
        );
        assert_eq!(c.exp, 1_000 + feedback::TTL_MS);
    }
}
