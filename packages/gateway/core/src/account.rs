//! AccountDO protocol (internal-contracts §3). Types only: the Durable Object
//! lives in `packages/billing`.

use serde::{Deserialize, Serialize};
use snapfzz_shared_core::event::Mode;

/// Object name: `{account_id}:{mode}`. Test keys have their own balance.
pub fn object_name(account_id: &str, mode: Mode) -> String {
    format!("{account_id}:{}", mode.as_str())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReserveRequest {
    pub request_id: String,
    pub api_id: String,
    pub api_version: u32,
    pub key_id: String,
    pub list_credits: i64,
    /// The connection's daily limit in credits (OAuth tokens only). The
    /// AccountDO refuses a call that would take today's spend past it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_limit_credits: Option<i64>,
    /// How long the hold lasts, in ms. A job holds its credits until it ends;
    /// a synchronous call keeps the AccountDO's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_ms: Option<i64>,
    /// Do not use a free-call counter: pay in credits (a job too big for its monthly free call).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_free: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReserveReply {
    pub reservation_id: String,
    /// What this call costs after benefits and free calls (may be 0).
    pub credits: i64,
    /// Balance after holding `credits`.
    pub remaining: i64,
    /// Days of logs the account has (benefit `logs_30d`); absent from an
    /// AccountDO deployed before it was sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retention_days: Option<i64>,
    /// The free counter that pays for this call (`monthly:<benefit>:<period>`, a draw's grant, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_ref: Option<String>,
    /// The account has the priority queue perk (picked, or won as a trial) now.
    #[serde(default)]
    pub priority: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitRequest {
    pub reservation_id: String,
    pub status: u16,
    pub latency_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitReply {
    pub credits: i64,
    pub remaining: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseRequest {
    pub reservation_id: String,
}

/// What the gateway does with a held reservation once the domain Worker answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    Commit,
    Release,
}

/// Only a 2xx answer is charged (FR-CR-2). Everything else, including a
/// timeout (no status), releases the reservation.
pub fn settle(upstream_status: Option<u16>) -> Settle {
    match upstream_status {
        Some(s) if (200..300).contains(&s) => Settle::Commit,
        _ => Settle::Release,
    }
}

/// Credits the client is told were used, and the balance it is told remains.
/// `reserve` is what the DO held; `settle` decides whether it stays spent.
pub fn credits_after(reserve: &ReserveReply, settle: Settle) -> (i64, i64) {
    match settle {
        Settle::Commit => (reserve.credits, reserve.remaining),
        Settle::Release => (0, reserve.remaining + reserve.credits),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(object_name("acc_1", Mode::Test), "acc_1:test");
        assert_eq!(object_name("acc_1", Mode::Live), "acc_1:live");
    }

    #[test]
    fn only_2xx_is_charged() {
        for s in 200..300 {
            assert_eq!(settle(Some(s)), Settle::Commit);
        }
        for s in (100..200).chain(300..600) {
            assert_eq!(settle(Some(s)), Settle::Release, "{s}");
        }
        assert_eq!(settle(None), Settle::Release);
    }

    #[test]
    fn credits_shown_to_client() {
        let r = ReserveReply {
            retention_days: None,
            reservation_id: "r".into(),
            credits: 5,
            remaining: 95,
            free_ref: None,
            priority: false,
        };
        assert_eq!(credits_after(&r, Settle::Commit), (5, 95));
        assert_eq!(credits_after(&r, Settle::Release), (0, 100));
    }
}
