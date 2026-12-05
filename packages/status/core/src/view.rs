//! The public status view (`GET /v1/status`), built only from stored checks.
//! Nothing is filled in: a day without checks has `pct: null`, and a component
//! without a recent check is `unknown`.

use crate::check::{Run, State};
use crate::component::{COMPONENTS, Component};
use crate::tally::{Rollup, Tally, days_from_hours, rollups};
use crate::{BAR_DAYS, DAY_MS, HOUR_MS, MINUTE_MS, floor};
use serde::Serialize;
use snapfzz_shared_core::time::{date, rfc3339};
use std::collections::{BTreeMap, BTreeSet};

/// A component whose last check is older than this is `unknown`.
pub const STALE_MS: i64 = 3 * MINUTE_MS;

/// Incidents listed in the view, newest first.
pub const MAX_INCIDENTS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incident {
    pub id: i64,
    pub component: String,
    /// The first failed check.
    pub started: i64,
    /// The first good check after it; `None` while it lasts.
    pub ended: Option<i64>,
}

/// What the store read. Ranges are the store's choice; the view only uses what
/// falls inside its windows, and prefers a stored rollup over raw runs.
pub struct Inputs<'a> {
    pub now: i64,
    pub since: Option<i64>,
    /// The latest run, however old.
    pub last: Option<&'a Run>,
    /// Runs of the hours that have no hour rollup yet (at least the current hour).
    pub runs: &'a [Run],
    /// Hour rollups covering at least the last 24 hours and the days not yet rolled up.
    pub hours: &'a [Rollup],
    /// Day rollups of the last 90 days.
    pub days: &'a [Rollup],
    /// Incidents that started in the last 90 days, and any still open.
    pub incidents: &'a [Incident],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Operational,
    Degraded,
    Down,
    Unknown,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct WindowView {
    pub checks: u32,
    pub ok: u32,
    pub pct: Option<f64>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Windows {
    #[serde(rename = "24h")]
    pub h24: WindowView,
    #[serde(rename = "7d")]
    pub d7: WindowView,
    #[serde(rename = "30d")]
    pub d30: WindowView,
    #[serde(rename = "90d")]
    pub d90: WindowView,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Latency {
    pub p50_ms: Option<u32>,
    pub p95_ms: Option<u32>,
    pub samples: u64,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct DayView {
    pub date: String,
    pub checks: u32,
    pub ok: u32,
    pub slow: u32,
    pub down: u32,
    pub pct: Option<f64>,
    pub incidents: u32,
    pub p50_ms: Option<u32>,
    pub p95_ms: Option<u32>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ComponentView {
    pub id: String,
    pub name: String,
    pub status: Status,
    pub last_checked: Option<String>,
    pub last_code: Option<u16>,
    pub last_ms: Option<u32>,
    pub uptime: Windows,
    pub latency_24h: Latency,
    /// Oldest first; the last entry is today (UTC) so far.
    pub days: Vec<DayView>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct OverallView {
    pub uptime: Windows,
    pub days: Vec<DayView>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct IncidentView {
    pub id: i64,
    pub component: String,
    pub name: String,
    pub started: String,
    pub ended: Option<String>,
    pub minutes: i64,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct View {
    pub generated_at: String,
    pub monitoring_since: Option<String>,
    pub interval_s: i64,
    pub status: Status,
    pub overall: OverallView,
    pub components: Vec<ComponentView>,
    pub incidents: Vec<IncidentView>,
}

fn window(t: &Tally) -> WindowView {
    WindowView {
        checks: t.checks(),
        ok: t.ok(),
        pct: t.pct(),
    }
}

/// Hour tallies by component: stored rollups first, then runs of any hour that
/// has no stored rollup.
fn hour_map(hours: &[Rollup], runs: &[Run]) -> BTreeMap<String, BTreeMap<i64, Tally>> {
    let mut out: BTreeMap<String, BTreeMap<i64, Tally>> = BTreeMap::new();
    let stored: BTreeSet<(&str, i64)> =
        hours.iter().map(|h| (h.component.as_str(), h.at)).collect();
    for h in hours {
        out.entry(h.component.clone())
            .or_default()
            .insert(h.at, h.tally.clone());
    }
    for r in rollups(runs, HOUR_MS)
        .into_iter()
        .filter(|r| !stored.contains(&(r.component.as_str(), r.at)))
    {
        out.entry(r.component).or_default().insert(r.at, r.tally);
    }
    out
}

fn day_view(day: i64, t: &Tally, incidents: u32) -> DayView {
    DayView {
        date: date(day),
        checks: t.checks(),
        ok: t.ok(),
        slow: t.slow,
        down: t.down,
        pct: t.pct(),
        incidents,
        p50_ms: t.lat.percentile(500),
        p95_ms: t.lat.percentile(950),
    }
}

/// The 90 day tallies of one component, oldest first.
fn day_tallies(
    today: i64,
    stored: &BTreeMap<i64, Tally>,
    hours: &BTreeMap<i64, Tally>,
) -> Vec<(i64, Tally)> {
    let from_hours: BTreeMap<i64, Tally> = days_from_hours(
        &hours
            .iter()
            .map(|(at, t)| Rollup {
                at: *at,
                component: String::new(),
                tally: t.clone(),
            })
            .collect::<Vec<_>>(),
    )
    .into_iter()
    .map(|r| (r.at, r.tally))
    .collect();
    (0..BAR_DAYS)
        .map(|i| {
            let day = today - (BAR_DAYS - 1 - i) * DAY_MS;
            let t = match (day < today, stored.get(&day)) {
                (true, Some(t)) => t.clone(),
                _ => from_hours.get(&day).cloned().unwrap_or_default(),
            };
            (day, t)
        })
        .collect()
}

fn windows(days: &[(i64, Tally)], h24: &Tally) -> Windows {
    let last = |n: usize| {
        let mut t = Tally::default();
        for (_, d) in days.iter().rev().take(n) {
            t.merge(d);
        }
        window(&t)
    };
    Windows {
        h24: window(h24),
        d7: last(7),
        d30: last(30),
        d90: last(90),
    }
}

fn status_of(c: &Component, input: &Inputs) -> Status {
    let Some(last) = input.last.filter(|r| input.now - r.minute <= STALE_MS) else {
        return Status::Unknown;
    };
    let Some(check) = last.get(c.id) else {
        return Status::Unknown;
    };
    let open = input
        .incidents
        .iter()
        .any(|i| i.component == c.id && i.ended.is_none());
    match (open, check.st) {
        (true, _) => Status::Down,
        (false, State::Down | State::Slow) => Status::Degraded,
        (false, State::Up) => Status::Operational,
    }
}

fn overall_status(all: &[Status]) -> Status {
    let known: Vec<Status> = all
        .iter()
        .copied()
        .filter(|s| *s != Status::Unknown)
        .collect();
    if known.is_empty() {
        Status::Unknown
    } else if known.contains(&Status::Down) {
        Status::Down
    } else if known.contains(&Status::Degraded) {
        Status::Degraded
    } else {
        Status::Operational
    }
}

fn incidents_on(list: &[Incident], component: Option<&str>, day: i64) -> u32 {
    list.iter()
        .filter(|i| component.is_none_or(|c| i.component == c) && floor(i.started, DAY_MS) == day)
        .count() as u32
}

pub fn build(input: &Inputs) -> View {
    let today = floor(input.now, DAY_MS);
    let hour = floor(input.now, HOUR_MS);
    let hours = hour_map(input.hours, input.runs);
    let mut stored_days: BTreeMap<String, BTreeMap<i64, Tally>> = BTreeMap::new();
    for d in input.days {
        stored_days
            .entry(d.component.clone())
            .or_default()
            .insert(d.at, d.tally.clone());
    }
    let empty = BTreeMap::new();
    let mut all_days: Vec<Tally> = vec![Tally::default(); BAR_DAYS as usize];
    let mut all_h24 = Tally::default();
    let mut components = Vec::with_capacity(COMPONENTS.len());
    for c in COMPONENTS {
        let h = hours.get(c.id).unwrap_or(&empty);
        let mut h24 = Tally::default();
        for (_, t) in h.range(hour - 23 * HOUR_MS..) {
            h24.merge(t);
        }
        let days = day_tallies(today, stored_days.get(c.id).unwrap_or(&empty), h);
        for (i, (_, t)) in days.iter().enumerate() {
            all_days[i].merge(t);
        }
        all_h24.merge(&h24);
        let last = input.last.and_then(|r| r.get(c.id).map(|k| (r.minute, k)));
        components.push(ComponentView {
            id: c.id.into(),
            name: c.name.into(),
            status: status_of(c, input),
            last_checked: last.map(|(m, _)| rfc3339(m)),
            last_code: last.and_then(|(_, k)| k.answered().then_some(k.s)),
            last_ms: last.and_then(|(_, k)| k.answered().then_some(k.ms)),
            uptime: windows(&days, &h24),
            latency_24h: Latency {
                p50_ms: h24.lat.percentile(500),
                p95_ms: h24.lat.percentile(950),
                samples: h24.lat.len(),
            },
            days: days
                .iter()
                .map(|(d, t)| day_view(*d, t, incidents_on(input.incidents, Some(c.id), *d)))
                .collect(),
        });
    }
    let day_starts: Vec<i64> = (0..BAR_DAYS)
        .map(|i| today - (BAR_DAYS - 1 - i) * DAY_MS)
        .collect();
    let overall_days: Vec<(i64, Tally)> = day_starts.iter().copied().zip(all_days).collect();
    let mut incidents: Vec<&Incident> = input.incidents.iter().collect();
    incidents.sort_by(|a, b| b.started.cmp(&a.started).then(b.id.cmp(&a.id)));
    View {
        generated_at: rfc3339(input.now),
        monitoring_since: input.since.map(rfc3339),
        interval_s: MINUTE_MS / 1000,
        status: overall_status(&components.iter().map(|c| c.status).collect::<Vec<_>>()),
        overall: OverallView {
            uptime: windows(&overall_days, &all_h24),
            days: overall_days
                .iter()
                .map(|(d, t)| day_view(*d, t, incidents_on(input.incidents, None, *d)))
                .collect(),
        },
        components,
        incidents: incidents
            .into_iter()
            .take(MAX_INCIDENTS)
            .map(|i| IncidentView {
                id: i.id,
                component: i.component.clone(),
                name: crate::component::by_id(&i.component)
                    .map_or_else(|| i.component.clone(), |c| c.name.to_string()),
                started: rfc3339(i.started),
                ended: i.ended.map(rfc3339),
                minutes: (i.ended.unwrap_or(input.now) - i.started).max(0) / MINUTE_MS,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
