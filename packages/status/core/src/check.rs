//! One check of one component, and the incident rule.

use crate::MINUTE_MS;
use crate::component::{Component, TIMEOUT_MS};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// A 2xx answer within the component's slow limit.
    Up,
    /// A 2xx answer, slower than the slow limit. Counts as available.
    Slow,
    /// Any other status, a redirect, a network error or no answer in time.
    Down,
}

impl State {
    pub fn available(self) -> bool {
        self != State::Down
    }
}

/// What the probe saw. `status` is `None` when nothing answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probe {
    pub status: Option<u16>,
    pub ms: u32,
}

pub fn classify(c: &Component, p: &Probe) -> State {
    match p.status {
        Some(s) if (200..300).contains(&s) && p.ms >= TIMEOUT_MS => State::Down,
        Some(s) if (200..300).contains(&s) && p.ms >= c.slow_ms => State::Slow,
        Some(s) if (200..300).contains(&s) => State::Up,
        _ => State::Down,
    }
}

/// One component's result inside a stored run. `s` is the HTTP status, 0 when
/// nothing answered; `ms` is the time to the response headers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub c: String,
    pub s: u16,
    pub ms: u32,
    pub st: State,
}

impl Check {
    pub fn new(c: &Component, p: Probe) -> Check {
        Check {
            c: c.id.to_string(),
            s: p.status.unwrap_or(0),
            ms: p.ms,
            st: classify(c, &p),
        }
    }

    pub fn answered(&self) -> bool {
        self.s != 0
    }
}

/// One probe run: every component, checked in the same minute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Unix ms of the start of the minute.
    pub minute: i64,
    pub checks: Vec<Check>,
}

impl Run {
    pub fn get(&self, component: &str) -> Option<&Check> {
        self.checks.iter().find(|c| c.c == component)
    }
}

/// The `body` column of `status_check`.
pub fn encode(checks: &[Check]) -> String {
    serde_json::to_string(checks).unwrap_or_else(|_| "[]".into())
}

pub fn decode(body: &str) -> Result<Vec<Check>, String> {
    serde_json::from_str(body).map_err(|e| format!("bad status_check body: {e}"))
}

/// What a new check does to a component's incident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    None,
    /// Two checks in a row were down: an incident starts at the first of them.
    Open {
        started: i64,
    },
    /// The first check that is not down ends the open incident.
    Close {
        ended: i64,
    },
}

/// `prev` is the component's check in the run one minute before `minute`, if
/// that run exists. A single failed check is counted in uptime but is not an
/// incident.
pub fn transition(prev: Option<State>, now: State, minute: i64, open: bool) -> Transition {
    match (open, now) {
        (true, s) if s != State::Down => Transition::Close { ended: minute },
        (false, State::Down) if prev == Some(State::Down) => Transition::Open {
            started: minute - MINUTE_MS,
        },
        _ => Transition::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::by_id;

    fn api() -> &'static Component {
        by_id("api").expect("api")
    }

    #[test]
    fn classify_by_status_and_time() {
        let p = |status, ms| Probe { status, ms };
        assert_eq!(classify(api(), &p(Some(200), 80)), State::Up);
        assert_eq!(classify(api(), &p(Some(204), 1_499)), State::Up);
        assert_eq!(classify(api(), &p(Some(200), 1_500)), State::Slow);
        assert_eq!(classify(api(), &p(Some(200), TIMEOUT_MS)), State::Down);
        assert_eq!(classify(api(), &p(Some(301), 20)), State::Down);
        assert_eq!(classify(api(), &p(Some(503), 20)), State::Down);
        assert_eq!(classify(api(), &p(None, 10_000)), State::Down);
    }

    #[test]
    fn body_round_trips() {
        let checks = vec![
            Check::new(
                api(),
                Probe {
                    status: Some(200),
                    ms: 42,
                },
            ),
            Check::new(
                api(),
                Probe {
                    status: None,
                    ms: 10_000,
                },
            ),
        ];
        let body = encode(&checks);
        assert_eq!(
            body,
            r#"[{"c":"api","s":200,"ms":42,"st":"up"},{"c":"api","s":0,"ms":10000,"st":"down"}]"#
        );
        assert_eq!(decode(&body), Ok(checks));
        assert!(decode("{").is_err());
    }

    #[test]
    fn incidents_need_two_failures_and_end_on_the_first_good_check() {
        let m = 10 * MINUTE_MS;
        assert_eq!(transition(None, State::Down, m, false), Transition::None);
        assert_eq!(
            transition(Some(State::Up), State::Down, m, false),
            Transition::None
        );
        assert_eq!(
            transition(Some(State::Down), State::Down, m, false),
            Transition::Open {
                started: m - MINUTE_MS
            }
        );
        assert_eq!(
            transition(Some(State::Down), State::Down, m, true),
            Transition::None
        );
        assert_eq!(
            transition(Some(State::Down), State::Slow, m, true),
            Transition::Close { ended: m }
        );
        assert_eq!(
            transition(None, State::Up, m, true),
            Transition::Close { ended: m }
        );
        assert_eq!(
            transition(Some(State::Up), State::Up, m, false),
            Transition::None
        );
    }
}
