//! The raw event the gateway sends to `EVENTS` after commit or release
//! (ADR-015). It is the only per-request write.

use serde_json::Value;
use snapfzz_shared_core::event::{Channel, Mode, RawEvent};
use snapfzz_shared_core::exchange::{self, Body, Exchange, Message};

/// Everything known about a finished request.
pub struct Finished<'a> {
    pub request_id: &'a str,
    pub started_ms: i64,
    pub now_ms: i64,
    pub account_id: &'a str,
    pub key_id: &'a str,
    pub mode: Mode,
    pub api_id: &'a str,
    pub api_version: u32,
    pub tier: &'a str,
    pub status: u16,
    pub error_code: Option<&'a str>,
    pub credits_list: i64,
    pub pricing_version: &'a str,
    pub reservation_id: Option<&'a str>,
    pub channel: Channel,
    pub colo: &'a str,
    pub exchange: Option<Exchange>,
    pub retention_days: i64,
}

/// What went over the wire, before redaction.
pub struct Wire<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: Option<&'a str>,
    pub request_headers: Vec<(String, String)>,
    pub request_body: &'a [u8],
    pub response_headers: Vec<(String, String)>,
    pub response_body: &'a Value,
}

/// The audit record of a call (ADR-031): safe headers, redacted and capped bodies.
pub fn exchange(w: &Wire<'_>) -> Exchange {
    Exchange {
        method: exchange::method(w.method),
        path: exchange::path_with_query(w.path, w.query),
        request: Message {
            headers: exchange::headers(
                w.request_headers
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str())),
            ),
            body: Body::from_bytes(w.request_body),
        },
        response: Message {
            headers: exchange::headers(
                w.response_headers
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str())),
            ),
            body: Body::from_response(w.response_body),
        },
    }
}

pub fn raw_event(f: &Finished<'_>) -> RawEvent {
    RawEvent {
        event_id: f.request_id.to_string(),
        ts: f.started_ms,
        account_id: f.account_id.to_string(),
        key_id: f.key_id.to_string(),
        mode: f.mode,
        api_id: f.api_id.to_string(),
        api_version: f.api_version,
        tier: f.tier.to_string(),
        status: f.status,
        error_code: f.error_code.map(str::to_string),
        credits_list: f.credits_list,
        pricing_version: f.pricing_version.to_string(),
        lease_id: f.reservation_id.map(str::to_string),
        channel: f.channel,
        colo: f.colo.to_string(),
        latency_ms: (f.now_ms - f.started_ms).max(0),
        exchange: f.exchange.clone(),
        retention_days: f.retention_days,
    }
    .fit_queue()
}

/// Channel from the `X-Snapfzz-Channel` header sent by the MCP Worker or the x402
/// path. Callers only trust it when the request carries a valid internal
/// signature; everything else is plain HTTP.
pub fn channel(header: Option<&str>, signed: bool) -> Channel {
    match (signed, header) {
        (true, Some("mcp")) => Channel::Mcp,
        (true, Some("x402")) => Channel::X402,
        _ => Channel::Http,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_matches_the_response() {
        let e = raw_event(&Finished {
            retention_days: 30,
            request_id: "req_1",
            started_ms: 1_000,
            now_ms: 1_042,
            account_id: "acc_1",
            key_id: "key_1",
            mode: Mode::Test,
            api_id: "evm.tx.batch",
            api_version: 2,
            tier: "light",
            status: 503,
            error_code: Some("upstream_unavailable"),
            credits_list: 5,
            pricing_version: "p1",
            reservation_id: Some("res_1"),
            channel: Channel::Http,
            colo: "SIN",
            exchange: None,
        });
        assert_eq!(e.event_id, "req_1");
        assert_eq!(e.latency_ms, 42);
        assert!(!e.billable());
        assert_eq!(e.error_code.as_deref(), Some("upstream_unavailable"));
        assert_eq!(e.lease_id.as_deref(), Some("res_1"));
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["mode"], "test");
        assert_eq!(json["channel"], "http");
    }

    #[test]
    fn exchange_keeps_what_is_safe() {
        let body = serde_json::json!({ "error": { "code": "evm.invalid_hex", "feedback_url": "https://a/v1/feedback/t" } });
        let ex = exchange(&Wire {
            method: "post",
            path: "/v1/evm/tx/decode",
            query: Some("verbose=1"),
            request_headers: vec![
                ("Authorization".into(), "Bearer snapfzz_live_x".into()),
                ("Content-Type".into(), "application/json".into()),
            ],
            request_body: br#"{"tx":"0x"}"#,
            response_headers: vec![
                ("X-Request-Id".into(), "req_1".into()),
                ("X-Feedback-Url".into(), "https://a/v1/feedback/t".into()),
            ],
            response_body: &body,
        });
        assert_eq!(ex.method, "POST");
        assert_eq!(ex.path, "/v1/evm/tx/decode?verbose=1");
        assert_eq!(
            ex.request.headers.keys().collect::<Vec<_>>(),
            ["content-type"]
        );
        assert_eq!(
            ex.response.headers.keys().collect::<Vec<_>>(),
            ["x-request-id"]
        );
        assert_eq!(ex.request.body.text, r#"{"tx":"0x"}"#);
        assert!(!ex.response.body.text.contains("feedback"));
        let json = serde_json::to_string(&ex).unwrap();
        assert!(!json.contains("snapfzz_live_") && !json.contains("/v1/feedback/"));
    }

    #[test]
    fn worst_case_event_fits_a_queue_message() {
        // Queue messages are at most 128 KB (MEM-024). Worst case: huge bodies of
        // control characters (six bytes each once escaped), the most headers, long values.
        let nasty = "\u{1}".repeat(200_000);
        let many: Vec<(String, String)> = (0..100)
            .map(|i| (format!("x-header-{i}"), "v".repeat(2_000)))
            .collect();
        let body = serde_json::json!({ "x": nasty });
        let ex = exchange(&Wire {
            method: "POST",
            path: &"/p".repeat(2_000),
            query: None,
            request_headers: many.clone(),
            request_body: nasty.as_bytes(),
            response_headers: many,
            response_body: &body,
        });
        let json = serde_json::to_string(&ex).unwrap();
        assert!(json.len() < 110_000, "{} bytes", json.len());
    }

    #[test]
    fn long_header_names_and_methods_cannot_break_the_queue_message() {
        // Header names and the method are the client's, and were not cut.
        let many: Vec<(String, String)> = (0..100)
            .map(|i| (format!("x-{i}-{}", "n".repeat(8_000)), "v".into()))
            .collect();
        let method = "M".repeat(30_000);
        let ex = exchange(&Wire {
            method: &method,
            path: "/p",
            query: None,
            request_headers: many,
            request_body: b"{}",
            response_headers: vec![],
            response_body: &serde_json::json!({}),
        });
        let e = raw_event(&Finished {
            retention_days: 30,
            request_id: "req_1",
            started_ms: 1,
            now_ms: 2,
            account_id: "acc_1",
            key_id: "key_1",
            mode: Mode::Live,
            api_id: "evm.tx.decode",
            api_version: 1,
            tier: "light",
            status: 200,
            error_code: None,
            credits_list: 1,
            pricing_version: "p1",
            reservation_id: None,
            channel: Channel::Http,
            colo: "SIN",
            exchange: Some(ex),
        });
        assert!(serde_json::to_vec(&e).unwrap().len() < 120_000);
    }

    #[test]
    fn an_event_that_is_still_too_large_loses_headers_then_exchange() {
        let mut e = raw_event(&Finished {
            retention_days: 30,
            request_id: "req_1",
            started_ms: 1,
            now_ms: 2,
            account_id: "acc_1",
            key_id: "key_1",
            mode: Mode::Live,
            api_id: "a",
            api_version: 1,
            tier: "light",
            status: 200,
            error_code: None,
            credits_list: 1,
            pricing_version: "p1",
            reservation_id: None,
            channel: Channel::Http,
            colo: "SIN",
            exchange: Some(Exchange::default()),
        });
        e.exchange.as_mut().unwrap().request.body.text = "x".repeat(200_000);
        let e = e.fit_queue();
        assert!(e.exchange.is_none(), "the event still has to be counted");
    }

    #[test]
    fn channel_needs_a_signature() {
        assert_eq!(channel(Some("mcp"), true), Channel::Mcp);
        assert_eq!(channel(Some("x402"), true), Channel::X402);
        assert_eq!(channel(Some("mcp"), false), Channel::Http);
        assert_eq!(channel(None, true), Channel::Http);
        assert_eq!(channel(Some("other"), true), Channel::Http);
    }
}
