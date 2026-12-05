//! The raw event the gateway sends to `EVENTS` after commit or release
//! (ADR-015). It is the only per-request write.

use snapfzz_shared_core::event::{Channel, Mode, RawEvent};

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
    }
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
    fn channel_needs_a_signature() {
        assert_eq!(channel(Some("mcp"), true), Channel::Mcp);
        assert_eq!(channel(Some("x402"), true), Channel::X402);
        assert_eq!(channel(Some("mcp"), false), Channel::Http);
        assert_eq!(channel(None, true), Channel::Http);
        assert_eq!(channel(Some("other"), true), Channel::Http);
    }
}
