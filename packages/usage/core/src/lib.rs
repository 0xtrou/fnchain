//! Usage: raw events in, minute aggregates and dashboard summaries out.
//! Pure: the indexer and read Workers only do I/O around these functions.
//!
//! Semantics (ADR-015, internal-contracts.md §7):
//! - an event counts once, whatever the number of deliveries (`event_id`);
//! - a call is `ok` when its status is 2xx, and only then carries credits;
//! - `credits` is the tier list price on the event (`credits_list`), before
//!   benefits; the ledger in billing holds what was actually charged.

pub mod audit;
pub mod errors;
pub mod logs;

use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::event::{Channel, Mode, RawEvent};
use snapfzz_shared_core::{ApiError, time};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub const MINUTE_MS: i64 = 60_000;
pub const DAY_MS: i64 = 86_400_000;
/// `usage_call` keeps this long (the audit log reads it, ADR-031). Older events
/// only live in R2.
pub const CALL_RETENTION_MS: i64 = 30 * DAY_MS;
/// `usage_minute` keeps this long: the dashboard reads at most 90 days
/// (`Range::parse`), plus a margin. Older minutes are pruned when the
/// account's next batch is indexed.
pub const MINUTE_RETENTION_MS: i64 = 100 * DAY_MS;
/// Events older than this are archived in R2 but not aggregated: their
/// `usage_call` rows may already be pruned, so a recompute would be partial.
pub const LATE_CUTOFF_MS: i64 = CALL_RETENTION_MS - DAY_MS;

/// Request start truncated to the minute.
pub fn minute_of(ts_ms: i64) -> i64 {
    ts_ms - ts_ms.rem_euclid(MINUTE_MS)
}

/// Credits an event adds to usage: its list price when the call succeeded.
pub fn credits_of(e: &RawEvent) -> i64 {
    if e.billable() {
        e.credits_list.max(0)
    } else {
        0
    }
}

/// Keep the first event for each `event_id` (retries send duplicates).
pub fn dedupe(events: Vec<RawEvent>) -> Vec<RawEvent> {
    let mut seen = HashSet::new();
    events
        .into_iter()
        .filter(|e| seen.insert(e.event_id.clone()))
        .collect()
}

/// An event as stored in `usage_call`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRow {
    pub event_id: String,
    pub account_id: String,
    pub mode: Mode,
    pub ts: i64,
    pub minute: i64,
    pub api_id: String,
    pub api_version: u32,
    pub key_id: String,
    pub status: u16,
    pub ok: bool,
    pub credits: i64,
    pub latency_ms: i64,
    /// Index fields for the audit log (ADR-031). No bodies.
    pub method: String,
    pub path: String,
    pub error_code: Option<String>,
    pub channel: Channel,
    /// An audit object exists in R2 for this call.
    pub has_exchange: bool,
    /// Days the account may look back at this call.
    pub keep_days: i64,
}

impl From<&RawEvent> for CallRow {
    fn from(e: &RawEvent) -> Self {
        CallRow {
            event_id: e.event_id.clone(),
            account_id: e.account_id.clone(),
            mode: e.mode,
            ts: e.ts,
            minute: minute_of(e.ts),
            api_id: e.api_id.clone(),
            api_version: e.api_version,
            key_id: e.key_id.clone(),
            status: e.status,
            ok: e.billable(),
            credits: credits_of(e),
            latency_ms: e.latency_ms.max(0),
            method: e
                .exchange
                .as_ref()
                .map_or_else(String::new, |x| x.method.clone()),
            path: e
                .exchange
                .as_ref()
                .map_or_else(String::new, |x| x.path.clone()),
            error_code: e.error_code.clone(),
            channel: e.channel,
            has_exchange: e.exchange.is_some(),
            keep_days: e.retention_days.max(1),
        }
    }
}

/// One `(account, mode, minute)` cell: the unit the indexer recomputes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub account_id: String,
    pub mode: Mode,
    pub minute: i64,
}

/// Distinct cells touched by these events, sorted.
pub fn cells(events: &[RawEvent]) -> Vec<Cell> {
    events
        .iter()
        .map(|e| Cell {
            account_id: e.account_id.clone(),
            mode: e.mode,
            minute: minute_of(e.ts),
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// A row of `usage_minute`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MinuteRow {
    pub account_id: String,
    pub mode: Mode,
    pub api_id: String,
    pub api_version: u32,
    pub key_id: String,
    pub minute: i64,
    pub calls: i64,
    pub ok: i64,
    pub errors: i64,
    pub credits: i64,
}

/// Aggregate events into minute rows, counting each `event_id` once. The
/// indexer's SQL recompute produces the same rows from `usage_call`.
pub fn aggregate(events: &[RawEvent]) -> Vec<MinuteRow> {
    type Key = (String, Mode, String, u32, String, i64);
    let mut seen = HashSet::new();
    let mut m: BTreeMap<Key, MinuteRow> = BTreeMap::new();
    for e in events {
        if !seen.insert(e.event_id.as_str()) {
            continue;
        }
        let c = CallRow::from(e);
        let key = (
            c.account_id.clone(),
            c.mode,
            c.api_id.clone(),
            c.api_version,
            c.key_id.clone(),
            c.minute,
        );
        let row = m.entry(key).or_insert_with(|| MinuteRow {
            account_id: c.account_id.clone(),
            mode: c.mode,
            api_id: c.api_id.clone(),
            api_version: c.api_version,
            key_id: c.key_id.clone(),
            minute: c.minute,
            calls: 0,
            ok: 0,
            errors: 0,
            credits: 0,
        });
        row.calls += 1;
        row.ok += i64::from(c.ok);
        row.errors += i64::from(!c.ok);
        row.credits += c.credits;
    }
    m.into_values().collect()
}

/// Newline-delimited JSON, one event per line. The exchange is not repeated
/// here: it has its own object per request (`audit::key`, ADR-031).
pub fn ndjson(events: &[RawEvent]) -> String {
    let mut out = String::new();
    for e in events {
        let slim = RawEvent {
            exchange: None,
            ..e.clone()
        };
        if let Ok(l) = serde_json::to_string(&slim) {
            out.push_str(&l);
            out.push('\n');
        }
    }
    out
}

/// Id of a batch: a hash of its sorted event ids. A redelivered batch gets the
/// same R2 key, so the object is overwritten, not duplicated.
pub fn batch_id(events: &[RawEvent]) -> String {
    let mut ids: Vec<&str> = events.iter().map(|e| e.event_id.as_str()).collect();
    ids.sort_unstable();
    let mut h = Sha256::new();
    for id in ids {
        h.update(id.as_bytes());
        h.update(b"\n");
    }
    hex::encode(&h.finalize()[..8])
}

/// `raw/{yyyy}/{mm}/{dd}/{hh}/{batch}.ndjson`, by the batch's first event time.
pub fn r2_key(ts_ms: i64, batch: &str) -> String {
    let d = time::rfc3339(ts_ms);
    format!(
        "raw/{}/{}/{}/{}/{batch}.ndjson",
        &d[0..4],
        &d[5..7],
        &d[8..10],
        &d[11..13]
    )
}

/// Query limits of the read API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub days: i64,
    pub limit: i64,
    pub mode: Mode,
}

impl Range {
    /// Parse `days`, `limit` and `mode` from query values, with defaults 30, 50, live.
    pub fn parse(
        days: Option<&str>,
        limit: Option<&str>,
        mode: Option<&str>,
    ) -> Result<Range, ApiError> {
        let bad =
            |f: &str, m: &str| ApiError::new(&errors::INVALID_RANGE, m.to_string()).with_field(f);
        let days = match days {
            None => 30,
            Some(d) => d
                .parse()
                .ok()
                .filter(|d| (1..=90).contains(d))
                .ok_or_else(|| bad("days", "days must be 1 to 90."))?,
        };
        let limit = match limit {
            None => 50,
            Some(l) => l
                .parse()
                .ok()
                .filter(|l| (1..=200).contains(l))
                .ok_or_else(|| bad("limit", "limit must be 1 to 200."))?,
        };
        let mode = match mode {
            None => Mode::Live,
            Some(m) => Mode::parse(m).ok_or_else(|| bad("mode", "mode must be live or test."))?,
        };
        Ok(Range { days, limit, mode })
    }

    /// Start of the first day in the range (UTC), for `minute >= ?`.
    pub fn since_ms(&self, now_ms: i64) -> i64 {
        let today = now_ms - now_ms.rem_euclid(DAY_MS);
        today - (self.days - 1) * DAY_MS
    }
}

/// `usage_minute` grouped by UTC day, as the database returns it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DayRow {
    /// Days since the Unix epoch.
    pub day: i64,
    pub calls: i64,
    pub errors: i64,
    pub credits: i64,
}

/// Grouped by API or by key.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GroupRow {
    pub id: String,
    pub calls: i64,
    pub credits: i64,
}

fn groups(rows: &[GroupRow], field: &str) -> Vec<Value> {
    let mut v: Vec<&GroupRow> = rows.iter().collect();
    v.sort_by(|a, b| b.calls.cmp(&a.calls).then_with(|| a.id.cmp(&b.id)));
    v.iter()
        .map(|g| json!({ field: g.id, "calls": g.calls, "credits": credits_str(g.credits) }))
        .collect()
}

/// `GET /v1/usage` body: every day in the range (zeros included), by API, by
/// key, and totals. Rows count millicredits; the body carries credit strings.
pub fn summary(
    range: &Range,
    now_ms: i64,
    days: &[DayRow],
    by_api: &[GroupRow],
    by_key: &[GroupRow],
) -> Value {
    let first = range.since_ms(now_ms).div_euclid(DAY_MS);
    let mut out = Vec::new();
    let (mut calls, mut failed, mut credits) = (0, 0, 0);
    for d in first..first + range.days {
        let r = days.iter().find(|r| r.day == d);
        let (c, f, cr) = r.map_or((0, 0, 0), |r| (r.calls, r.errors, r.credits));
        calls += c;
        failed += f;
        credits += cr;
        out.push(json!({ "date": time::date(d * DAY_MS), "calls": c, "failed": f, "credits": credits_str(cr) }));
    }
    json!({
        "days": out,
        "by_api": groups(by_api, "api_id"),
        "by_key": groups(by_key, "key_id"),
        "totals": { "calls": calls, "failed": failed, "credits": credits_str(credits) },
    })
}

/// A row of recent calls.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RecentRow {
    pub ts: i64,
    pub request_id: String,
    pub api_id: String,
    pub key_id: String,
    pub status: i64,
    pub credits: i64,
    pub latency_ms: i64,
}

/// `GET /v1/usage/calls` body.
pub fn recent(rows: &[RecentRow]) -> Value {
    let calls: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({ "ts": time::rfc3339(r.ts), "request_id": r.request_id, "api_id": r.api_id,
                "key_id": r.key_id, "status": r.status, "credits": credits_str(r.credits), "latency_ms": r.latency_ms })
        })
        .collect();
    json!({ "calls": calls })
}

#[cfg(test)]
mod tests {
    use super::*;
    use snapfzz_shared_core::event::Channel;

    fn ev(id: &str, acc: &str, ts: i64, status: u16, credits: i64) -> RawEvent {
        RawEvent {
            retention_days: 30,
            event_id: id.into(),
            ts,
            account_id: acc.into(),
            key_id: "key_1".into(),
            mode: Mode::Live,
            api_id: "evm.tx.decode".into(),
            api_version: 1,
            tier: "instant".into(),
            status,
            error_code: None,
            credits_list: credits,
            pricing_version: "p".into(),
            lease_id: None,
            channel: Channel::Http,
            colo: String::new(),
            latency_ms: 7,
            exchange: None,
        }
    }

    /// Small deterministic generator for property-style loops.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) % n
        }
    }

    fn random_events(seed: u64, n: usize) -> Vec<RawEvent> {
        let mut r = Lcg(seed);
        (0..n)
            .map(|i| {
                let status = [200, 200, 200, 400, 402, 500][r.next(6) as usize];
                let mut e = ev(
                    &format!("req_{i}"),
                    ["acc_a", "acc_b"][r.next(2) as usize],
                    1_800_000_000_000 + (r.next(10 * 60) as i64) * 1000,
                    status,
                    [1, 5, 25][r.next(3) as usize],
                );
                e.api_id = ["evm.tx.decode", "evm.abi.encode"][r.next(2) as usize].into();
                e
            })
            .collect()
    }

    #[test]
    fn minutes_and_credits() {
        assert_eq!(minute_of(1_800_000_059_999), 1_800_000_000_000);
        assert_eq!(minute_of(120_001), 120_000);
        assert_eq!(credits_of(&ev("a", "x", 0, 200, 5)), 5);
        assert_eq!(credits_of(&ev("a", "x", 0, 204, 5)), 5);
        for failed in [400, 402, 429, 500, 503] {
            assert_eq!(credits_of(&ev("a", "x", 0, failed, 5)), 0, "{failed}");
        }
        assert_eq!(credits_of(&ev("a", "x", 0, 200, -3)), 0);
    }

    #[test]
    fn aggregate_counts_each_event_once() {
        let events = vec![
            ev("r1", "a", 60_000, 200, 5),
            ev("r1", "a", 60_000, 200, 5),
            ev("r2", "a", 61_000, 500, 5),
            ev("r3", "a", 125_000, 200, 1),
        ];
        let rows = aggregate(&events);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].calls, rows[0].ok, rows[0].errors, rows[0].credits),
            (2, 1, 1, 5)
        );
        assert_eq!((rows[1].calls, rows[1].credits), (1, 1));
        assert_eq!(dedupe(events).len(), 3);
    }

    #[test]
    fn redelivery_and_order_do_not_change_the_result() {
        for seed in 1..=40 {
            let events = random_events(seed, 300);
            let base = aggregate(&events);
            let total_ok: i64 = base.iter().map(|r| r.ok).sum();
            let total_credits: i64 = base.iter().map(|r| r.credits).sum();
            assert_eq!(
                total_ok,
                events.iter().filter(|e| e.billable()).count() as i64
            );
            assert_eq!(total_credits, events.iter().map(credits_of).sum::<i64>());
            assert_eq!(base.iter().map(|r| r.calls).sum::<i64>(), 300);

            // Every event delivered twice, in reverse order.
            let mut doubled = events.clone();
            doubled.extend(events.iter().rev().cloned());
            assert_eq!(aggregate(&doubled), base, "seed {seed}");

            // Splitting into batches and merging cell by cell gives the same totals.
            let (a, b) = events.split_at(123);
            let mut merged: BTreeMap<_, MinuteRow> = BTreeMap::new();
            for r in aggregate(a).into_iter().chain(aggregate(b)) {
                let k = (
                    r.account_id.clone(),
                    r.mode,
                    r.api_id.clone(),
                    r.api_version,
                    r.key_id.clone(),
                    r.minute,
                );
                merged
                    .entry(k)
                    .and_modify(|m| {
                        m.calls += r.calls;
                        m.ok += r.ok;
                        m.errors += r.errors;
                        m.credits += r.credits;
                    })
                    .or_insert(r);
            }
            assert_eq!(merged.into_values().collect::<Vec<_>>(), base);
        }
    }

    #[test]
    fn cells_are_distinct_and_sorted() {
        let c = cells(&[
            ev("a", "b", 61_000, 200, 1),
            ev("b", "a", 5_000, 200, 1),
            ev("c", "b", 119_999, 200, 1),
        ]);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].account_id, "a");
        assert_eq!(c[1].minute, 60_000);
    }

    #[test]
    fn batch_format() {
        let e = vec![
            ev("req_b", "a", 1_800_000_000_000, 200, 1),
            ev("req_a", "a", 1_800_000_000_000, 200, 1),
        ];
        let mut rev = e.clone();
        rev.reverse();
        assert_eq!(batch_id(&e), batch_id(&rev));
        assert_ne!(batch_id(&e), batch_id(&e[..1]));
        assert_eq!(r2_key(1_800_000_000_000, "x"), "raw/2027/01/15/08/x.ndjson");
        let text = ndjson(&e);
        assert_eq!(text.lines().count(), 2);
        let back: RawEvent = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(back, e[0]);
    }

    #[test]
    fn range_parsing() {
        let r = Range::parse(None, None, None).unwrap();
        assert_eq!((r.days, r.limit, r.mode), (30, 50, Mode::Live));
        assert_eq!(
            Range::parse(Some("7"), Some("200"), Some("test"))
                .unwrap()
                .mode,
            Mode::Test
        );
        for (d, l, m) in [
            (Some("0"), None, None),
            (Some("91"), None, None),
            (None, Some("201"), None),
            (None, None, Some("prod")),
            (Some("x"), None, None),
        ] {
            assert_eq!(
                Range::parse(d, l, m).unwrap_err().code(),
                "usage.invalid_range"
            );
        }
    }

    #[test]
    fn summary_fills_empty_days() {
        let now: i64 = 1_800_000_000_000;
        let today = now.div_euclid(DAY_MS);
        let range = Range {
            days: 3,
            limit: 50,
            mode: Mode::Live,
        };
        let days = vec![
            DayRow {
                day: today,
                calls: 10,
                errors: 2,
                credits: 8,
            },
            DayRow {
                day: today - 2,
                calls: 5,
                errors: 0,
                credits: 5,
            },
        ];
        let by_api = vec![
            GroupRow {
                id: "b".into(),
                calls: 5,
                credits: 5,
            },
            GroupRow {
                id: "a".into(),
                calls: 5,
                credits: 5,
            },
            GroupRow {
                id: "c".into(),
                calls: 9,
                credits: 9,
            },
        ];
        let s = summary(&range, now, &days, &by_api, &[]);
        let d = s["days"].as_array().unwrap();
        assert_eq!(d.len(), 3);
        assert_eq!(d[0]["calls"], 5);
        assert_eq!(d[1]["calls"], 0);
        assert_eq!(d[2]["date"], time::date(now));
        assert_eq!(
            s["totals"],
            json!({ "calls": 15, "failed": 2, "credits": "0.013" })
        );
        assert_eq!(s["by_api"][0]["api_id"], "c");
        assert_eq!(s["by_api"][1]["api_id"], "a");
        assert_eq!(range.since_ms(now), (today - 2) * DAY_MS);
    }
}
