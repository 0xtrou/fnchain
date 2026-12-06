//! The raw usage event: the only per-request write (ADR-015). The gateway
//! sends one for every request, success or not; the indexer aggregates them.

use crate::exchange::Exchange;
use serde::{Deserialize, Serialize};

/// Where a call came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Http,
    Mcp,
    X402,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Http => "http",
            Channel::Mcp => "mcp",
            Channel::X402 => "x402",
        }
    }
}

/// Key mode: live keys bill the account; test keys use the test balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Live,
    Test,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Live => "live",
            Mode::Test => "test",
        }
    }
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "live" => Some(Mode::Live),
            "test" => Some(Mode::Test),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawEvent {
    /// Same as `X-Request-Id`. Duplicates (retries) are removed at aggregation.
    pub event_id: String,
    /// Request start, Unix ms.
    pub ts: i64,
    pub account_id: String,
    pub key_id: String,
    pub mode: Mode,
    pub api_id: String,
    /// Major version served (ADR-025); 0 when the request never reached a version.
    #[serde(default)]
    pub api_version: u32,
    pub tier: String,
    /// HTTP status returned to the client. Only 2xx is billed (FR-CR-2).
    pub status: u16,
    /// Stable error code when the call failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// Tier price at request time, before benefits.
    pub credits_list: i64,
    pub pricing_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_id: Option<String>,
    pub channel: Channel,
    #[serde(default)]
    pub colo: String,
    pub latency_ms: i64,
    /// The request and response, redacted and capped (ADR-031). Absent on
    /// events from before the audit log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Exchange>,
    /// Days the account may look back at this request in its logs, from its
    /// settings at request time. Events from before it was sent keep 30.
    #[serde(default = "default_retention_days")]
    pub retention_days: i64,
}

fn default_retention_days() -> i64 {
    30
}

/// Most bytes of an event the gateway puts on the queue. A message is at most
/// 128 KB, about 100 bytes of it metadata (MEM-024); a message the queue refuses
/// would lose the whole event.
pub const QUEUE_EVENT_LIMIT: usize = 120_000;

impl RawEvent {
    /// This event, made small enough for one queue message whatever the request
    /// held: first without the headers, then without the exchange. The index row
    /// and the usage numbers do not depend on either.
    pub fn fit_queue(mut self) -> RawEvent {
        let size = |e: &RawEvent| serde_json::to_vec(e).map_or(usize::MAX, |v| v.len());
        if size(&self) > QUEUE_EVENT_LIMIT
            && let Some(x) = self.exchange.as_mut()
        {
            x.request.headers.clear();
            x.response.headers.clear();
        }
        if size(&self) > QUEUE_EVENT_LIMIT {
            self.exchange = None;
        }
        self
    }

    pub fn billable(&self) -> bool {
        (200..300).contains(&self.status)
    }
}
