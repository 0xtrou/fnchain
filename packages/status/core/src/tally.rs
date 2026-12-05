//! Counts of checks by state, with their latencies. A tally is what an hour row
//! or a day row stores, and windows are tallies merged together.

use crate::check::{Check, Run, State};
use crate::hist::Hist;
use crate::{DAY_MS, HOUR_MS, floor};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    pub up: u32,
    pub slow: u32,
    pub down: u32,
    /// Latency of the checks that got an answer.
    pub lat: Hist,
}

impl Tally {
    pub fn add(&mut self, c: &Check) {
        match c.st {
            State::Up => self.up += 1,
            State::Slow => self.slow += 1,
            State::Down => self.down += 1,
        }
        if c.answered() {
            self.lat.add(c.ms);
        }
    }

    pub fn merge(&mut self, o: &Tally) {
        self.up += o.up;
        self.slow += o.slow;
        self.down += o.down;
        self.lat.merge(&o.lat);
    }

    pub fn checks(&self) -> u32 {
        self.up + self.slow + self.down
    }

    /// Checks that found the component available (up or slow).
    pub fn ok(&self) -> u32 {
        self.up + self.slow
    }

    /// Percent available, rounded down to 3 decimals so that a failure never
    /// shows as 100. `None` without checks: no data is not uptime.
    pub fn pct(&self) -> Option<f64> {
        let n = u64::from(self.checks());
        (n > 0).then(|| (u64::from(self.ok()) * 100_000 / n) as f64 / 1000.0)
    }
}

/// One stored rollup row: a component's tally for the hour or day starting at `at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rollup {
    pub at: i64,
    pub component: String,
    pub tally: Tally,
}

/// Tallies of `runs`, grouped by the start of their hour or day (`unit`) and component.
pub fn rollups(runs: &[Run], unit: i64) -> Vec<Rollup> {
    let mut by: BTreeMap<(i64, String), Tally> = BTreeMap::new();
    for r in runs {
        for c in &r.checks {
            by.entry((floor(r.minute, unit), c.c.clone()))
                .or_default()
                .add(c);
        }
    }
    by.into_iter()
        .map(|((at, component), tally)| Rollup {
            at,
            component,
            tally,
        })
        .collect()
}

/// Day rollups from hour rollups: merge the hours of each UTC day.
pub fn days_from_hours(hours: &[Rollup]) -> Vec<Rollup> {
    let mut by: BTreeMap<(i64, String), Tally> = BTreeMap::new();
    for h in hours {
        debug_assert_eq!(h.at % HOUR_MS, 0);
        by.entry((floor(h.at, DAY_MS), h.component.clone()))
            .or_default()
            .merge(&h.tally);
    }
    by.into_iter()
        .map(|((at, component), tally)| Rollup {
            at,
            component,
            tally,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MINUTE_MS;

    fn chk(c: &str, s: u16, ms: u32, st: State) -> Check {
        Check {
            c: c.into(),
            s,
            ms,
            st,
        }
    }

    #[test]
    fn pct_rounds_down_and_is_none_without_checks() {
        let mut t = Tally::default();
        assert_eq!(t.pct(), None);
        for _ in 0..1439 {
            t.add(&chk("api", 200, 30, State::Up));
        }
        t.add(&chk("api", 0, 10_000, State::Down));
        assert_eq!(t.checks(), 1440);
        assert_eq!(t.pct(), Some(99.930));
        assert_eq!(t.lat.len(), 1439);
        let mut slow = Tally::default();
        slow.add(&chk("api", 200, 2_000, State::Slow));
        assert_eq!(slow.pct(), Some(100.0));
    }

    #[test]
    fn runs_roll_into_hours_then_days() {
        let base = 20_000 * DAY_MS;
        let runs: Vec<Run> = (0..180)
            .map(|i| Run {
                minute: base + 23 * HOUR_MS + i * MINUTE_MS,
                checks: vec![
                    chk("api", 200, 40, State::Up),
                    chk("web", 500, 30, if i == 5 { State::Down } else { State::Up }),
                ],
            })
            .collect();
        let hours = rollups(&runs, HOUR_MS);
        assert_eq!(hours.len(), 6);
        assert_eq!(hours[0].at, base + 23 * HOUR_MS);
        let days = days_from_hours(&hours);
        assert_eq!(days.len(), 4);
        let web_day1 = days
            .iter()
            .find(|d| d.at == base && d.component == "web")
            .expect("day");
        assert_eq!((web_day1.tally.checks(), web_day1.tally.down), (60, 1));
        assert_eq!(
            days.iter()
                .filter(|d| d.at == base + DAY_MS)
                .map(|d| d.tally.checks())
                .sum::<u32>(),
            240
        );
        assert_eq!(rollups(&runs, DAY_MS), days);
    }
}
