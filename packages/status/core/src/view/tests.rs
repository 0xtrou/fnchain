use super::*;
use crate::check::Check;

const DAY0: i64 = 20_400 * DAY_MS;

fn run(minute: i64, down: &[&str]) -> Run {
    Run {
        minute,
        checks: COMPONENTS
            .iter()
            .map(|c| {
                let bad = down.contains(&c.id);
                Check {
                    c: c.id.into(),
                    s: if bad { 0 } else { 200 },
                    ms: if bad { 10_000 } else { 40 },
                    st: if bad { State::Down } else { State::Up },
                }
            })
            .collect(),
    }
}

fn comp<'a>(v: &'a View, id: &str) -> &'a ComponentView {
    v.components.iter().find(|c| c.id == id).expect("component")
}

#[test]
fn no_data_is_unknown_and_never_counts_as_uptime() {
    let v = build(&Inputs {
        now: DAY0,
        since: None,
        last: None,
        runs: &[],
        hours: &[],
        days: &[],
        incidents: &[],
    });
    assert_eq!(v.status, Status::Unknown);
    assert_eq!(v.monitoring_since, None);
    let api = comp(&v, "api");
    assert_eq!(api.days.len(), 90);
    assert!(api.days.iter().all(|d| d.pct.is_none() && d.checks == 0));
    assert_eq!(
        api.uptime.d90,
        WindowView {
            checks: 0,
            ok: 0,
            pct: None
        }
    );
    assert_eq!(api.last_checked, None);
}

#[test]
fn live_runs_rollups_and_an_open_incident() {
    let now = DAY0 + 10 * HOUR_MS + 5 * MINUTE_MS + 20_000;
    // Ten minutes of the current hour and the hour before (not rolled up yet); the API is down for the last two.
    let runs: Vec<Run> = (0..70)
        .map(|i| {
            let m = DAY0 + 9 * HOUR_MS - 5 * MINUTE_MS + i * MINUTE_MS;
            run(m, if i >= 68 { &["api"] } else { &[] })
        })
        .collect();
    // A stored hour at 08:00 with one down check for the website, and a stored day the day before.
    let mut hour = Tally::default();
    for i in 0..60 {
        hour.add(&Check {
            c: "website".into(),
            s: if i == 0 { 503 } else { 200 },
            ms: 120,
            st: if i == 0 { State::Down } else { State::Up },
        });
    }
    let hours = vec![Rollup {
        at: DAY0 + 8 * HOUR_MS,
        component: "website".into(),
        tally: hour,
    }];
    let mut day = Tally::default();
    day.add(&Check {
        c: "api".into(),
        s: 200,
        ms: 40,
        st: State::Up,
    });
    let days = vec![Rollup {
        at: DAY0 - DAY_MS,
        component: "api".into(),
        tally: day,
    }];
    let incidents = vec![
        Incident {
            id: 1,
            component: "api".into(),
            started: runs[68].minute,
            ended: None,
        },
        Incident {
            id: 2,
            component: "billing".into(),
            started: DAY0 - 3 * DAY_MS,
            ended: Some(DAY0 - 3 * DAY_MS + 4 * MINUTE_MS),
        },
    ];
    let last = runs.last().cloned();
    let v = build(&Inputs {
        now,
        since: Some(DAY0 - DAY_MS),
        last: last.as_ref(),
        runs: &runs,
        hours: &hours,
        days: &days,
        incidents: &incidents,
    });

    assert_eq!(v.status, Status::Down);
    assert_eq!(
        v.monitoring_since.as_deref(),
        Some(rfc3339(DAY0 - DAY_MS).as_str())
    );
    let api = comp(&v, "api");
    assert_eq!(api.status, Status::Down);
    assert_eq!(api.last_code, None);
    // 70 runs today (the 5 minutes before 09:00 too) plus 1 check yesterday. The website's
    // stored 08:00 hour replaces its own runs of that hour, not the API's.
    assert_eq!(
        api.uptime.h24,
        WindowView {
            checks: 70,
            ok: 68,
            pct: Some(97.142)
        }
    );
    assert_eq!(api.uptime.d7.checks, 71);
    assert_eq!(api.days[89].date, date(DAY0));
    assert_eq!(
        (
            api.days[89].checks,
            api.days[89].down,
            api.days[89].incidents
        ),
        (70, 2, 1)
    );
    assert_eq!(api.days[88].checks, 1);
    assert_eq!(api.days[87].pct, None);
    assert_eq!(
        api.latency_24h,
        Latency {
            p50_ms: Some(50),
            p95_ms: Some(50),
            samples: 68
        }
    );

    let web = comp(&v, "website");
    assert_eq!(web.status, Status::Operational);
    assert_eq!(web.uptime.h24.checks, 125);
    assert_eq!(web.uptime.h24.ok, 124);
    assert_eq!(comp(&v, "billing").days[86].incidents, 1);

    assert_eq!(v.overall.days[89].checks, 70 * 7 + 55);
    assert_eq!(v.incidents.len(), 2);
    assert_eq!(v.incidents[0].id, 1);
    assert_eq!(v.incidents[0].ended, None);
    assert_eq!(v.incidents[1].minutes, 4);
    assert_eq!(v.incidents[1].name, "Billing");
}

#[test]
fn stored_hours_win_over_runs_and_slow_is_degraded() {
    let now = DAY0 + 2 * HOUR_MS + 30_000;
    let mut slow = run(DAY0 + 2 * HOUR_MS, &[]);
    slow.checks[0].st = State::Slow;
    let early = run(DAY0 + HOUR_MS, &["api"]);
    let mut stored = Tally::default();
    stored.add(&Check {
        c: "api".into(),
        s: 200,
        ms: 40,
        st: State::Up,
    });
    let hours = vec![Rollup {
        at: DAY0 + HOUR_MS,
        component: "api".into(),
        tally: stored,
    }];
    let runs = vec![early, slow.clone()];
    let v = build(&Inputs {
        now,
        since: Some(DAY0),
        last: Some(&slow),
        runs: &runs,
        hours: &hours,
        days: &[],
        incidents: &[],
    });
    assert_eq!(
        comp(&v, "api").uptime.h24,
        WindowView {
            checks: 2,
            ok: 2,
            pct: Some(100.0)
        }
    );
    assert_eq!(comp(&v, "website").status, Status::Degraded);
    assert_eq!(v.status, Status::Degraded);
    let stale = build(&Inputs {
        now: now + 4 * MINUTE_MS,
        since: Some(DAY0),
        last: Some(&slow),
        runs: &runs,
        hours: &hours,
        days: &[],
        incidents: &[],
    });
    assert_eq!(stale.status, Status::Unknown);
    assert_eq!(
        comp(&stale, "api").last_checked,
        Some(rfc3339(DAY0 + 2 * HOUR_MS))
    );
}

#[test]
fn view_serializes_with_window_names() {
    let v = build(&Inputs {
        now: DAY0,
        since: None,
        last: None,
        runs: &[],
        hours: &[],
        days: &[],
        incidents: &[],
    });
    let j = serde_json::to_value(&v).expect("json");
    assert!(
        j.pointer("/components/0/uptime/24h/pct")
            .is_some_and(|p| p.is_null())
    );
    assert_eq!(
        j.pointer("/status").and_then(|s| s.as_str()),
        Some("unknown")
    );
    assert_eq!(j.pointer("/interval_s").and_then(|s| s.as_i64()), Some(60));
}
