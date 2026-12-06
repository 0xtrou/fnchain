//! The th.legal guard tests, ported (decision table, dedupe, cross-site,
//! hard-ban switch, bursts, auto-watch off, no address).

use super::*;
use crate::burst::{FEEDBACK, KEY_MISS, SIGN_IN};
use crate::snapshot::{BanList, Settings};

const IP: &str = "198.51.100.7";
const T0: i64 = 1_800_000_000_000;
const BROWSER: &[(&str, &str)] = &[
    ("user-agent", "Mozilla/5.0 Chrome/126"),
    ("sec-fetch-mode", "navigate"),
    ("sec-ch-ua", "\"Chrome\""),
];

fn req(method: &str, path: &str, headers: &[(&str, &str)]) -> Inbound {
    Inbound {
        method: method.into(),
        url: format!("https://api.snapfzz.com{path}"),
        ip: Some(IP.into()),
        headers: headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..Inbound::default()
    }
}

fn get(path: &str, headers: &[(&str, &str)]) -> Inbound {
    req("GET", path, headers)
}

fn bans(ips: &[&str], fps: &[String], hard_ban: bool, auto_watch: bool) -> Lookup {
    Lookup::new(BanList {
        ips: ips.iter().map(|s| s.to_string()).collect(),
        fps: fps.to_vec(),
        settings: Settings {
            hard_ban,
            auto_watch,
        },
        ..BanList::default()
    })
}

fn none() -> Lookup {
    bans(&[], &[], false, true)
}

struct Run {
    state: State,
    n: u32,
}

impl Run {
    fn new() -> Self {
        Run {
            state: State::default(),
            n: 0,
        }
    }
    fn at(&mut self, r: &Inbound, b: &Lookup, surface: Surface, now: i64) -> Verdict {
        let n = &mut self.n;
        let mut id = || {
            *n += 1;
            format!("sev_{n}")
        };
        let mut ctx = Ctx {
            surface,
            bans: b,
            now,
            new_id: &mut id,
        };
        decide(r, &mut self.state, &mut ctx)
    }
    fn api(&mut self, r: &Inbound, b: &Lookup) -> Verdict {
        self.at(r, b, Surface::Api, T0)
    }
}

#[test]
fn clean_request_passes_with_no_event() {
    let v = Run::new().api(&get("/v1/evm/tx/decode", BROWSER), &none());
    assert_eq!(v, Verdict::of(Action::Pass));
}

#[test]
fn severe_with_hard_ban_off_is_404_and_watched() {
    let v = Run::new().api(&get("/.env", BROWSER), &none());
    assert_eq!(v.action, Action::Refuse404);
    let e = v.event.expect("event");
    assert_eq!(e.kind, EventKind::Severe);
    assert_eq!(
        (e.status, e.ip.as_str(), e.signature_id.as_str()),
        (404, IP, "dotenv")
    );
    assert!(!e.ban_candidate && !e.cross_site && e.browser_like);
    assert_eq!(e.surface, Surface::Api);
    assert!(e.check().is_ok(), "{:?}", e.check());
}

#[test]
fn every_event_carries_its_surface() {
    let v = Run::new().at(&get("/.env", &[]), &none(), Surface::Web, T0);
    assert_eq!(v.event.expect("event").surface, Surface::Web);
    let mut run = Run::new();
    let post = req("POST", "/v1/auth/magic-link", &[]);
    let mut last = None;
    for _ in 0..=SIGN_IN.limit {
        last = run.at(&post, &none(), Surface::Auth, T0).event.or(last);
    }
    assert_eq!(last.expect("burst event").surface, Surface::Auth);
}

#[test]
fn severe_from_a_tool_is_a_ban_candidate_but_only_watched() {
    let v = Run::new().api(
        &get("/wp-login.php", &[("user-agent", "python-requests/2.31")]),
        &none(),
    );
    let e = v.event.expect("event");
    assert!(e.ban_candidate);
    assert!(e.check().is_ok());
}

#[test]
fn severe_with_hard_ban_on_is_403() {
    let v = Run::new().api(&get("/.git/config", &[]), &bans(&[], &[], true, true));
    assert_eq!(v.action, Action::Refuse403);
    assert_eq!(v.event.expect("event").status, 403);
}

#[test]
fn cross_site_severe_is_never_acted_on() {
    let r = get(
        "/.env",
        &[("sec-fetch-site", "cross-site"), ("user-agent", "curl/8")],
    );
    let v = Run::new().api(&r, &bans(&[], &[], true, true));
    assert_eq!(v.action, Action::Refuse404);
    let e = v.event.expect("event");
    assert!(e.cross_site && !e.ban_candidate);
    assert_eq!(e.status, 404);
}

#[test]
fn active_ip_ban_and_fingerprint_ban_only_for_tools() {
    let v = Run::new().api(&get("/anything", BROWSER), &bans(&[IP], &[], false, true));
    assert_eq!(v, Verdict::of(Action::Banned403));
    let tool = get("/x", &[("user-agent", "curl/8")]);
    let fp = tool.fingerprint().fp;
    assert_eq!(
        Run::new().api(&tool, &bans(&[], &[fp], false, true)),
        Verdict::of(Action::Banned403)
    );
    let browser = get("/x", BROWSER);
    let bfp = browser.fingerprint().fp;
    assert_eq!(
        Run::new()
            .api(&browser, &bans(&[], &[bfp], false, true))
            .action,
        Action::Pass
    );
}

#[test]
fn a_banned_address_probing_is_not_reported_again() {
    let v = Run::new().api(&get("/.env", &[]), &bans(&[IP], &[], false, true));
    assert_eq!(v, Verdict::of(Action::Banned403));
}

#[test]
fn repeats_are_refused_but_recorded_once_per_window() {
    let mut run = Run::new();
    assert!(run.api(&get("/.env", &[]), &none()).event.is_some());
    assert_eq!(
        run.api(&get("/.env", &[]), &none()),
        Verdict::of(Action::Refuse404)
    );
    let later = run.at(&get("/.env", &[]), &none(), Surface::Api, T0 + 61_000);
    assert!(later.event.is_some());
}

#[test]
fn auto_watch_off_refuses_and_records_nothing() {
    let v = Run::new().api(&get("/.env", &[]), &bans(&[], &[], false, false));
    assert_eq!(v, Verdict::of(Action::Refuse404));
}

#[test]
fn no_address_is_refused_but_never_recorded_or_counted() {
    let mut r = get("/.env", &[]);
    r.ip = None;
    assert_eq!(Run::new().api(&r, &none()), Verdict::of(Action::Refuse404));
    let mut post = req("POST", "/v1/feedback/tok", &[]);
    post.ip = None;
    let mut run = Run::new();
    for _ in 0..100 {
        assert_eq!(run.api(&post, &none()).action, Action::Pass);
    }
}

#[test]
fn burst_429_after_the_limit_with_one_event_then_resets() {
    let mut run = Run::new();
    let post = req("POST", "/v1/feedback/tok.sig", &[]);
    for _ in 0..FEEDBACK.limit {
        assert_eq!(run.api(&post, &none()).action, Action::Pass);
    }
    let mut events = Vec::new();
    for _ in 0..3 {
        let v = run.api(&post, &none());
        assert!(matches!(v.action, Action::Limit429 { retry_after_s: 60 }));
        events.extend(v.event);
    }
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::Burst);
    assert_eq!(
        (events[0].status, events[0].signature_id.as_str()),
        (429, "burst-feedback")
    );
    assert!(events[0].check().is_ok());
    let next = run.at(&post, &none(), Surface::Api, T0 + 61_000);
    assert_eq!(next.action, Action::Pass, "the window ended");
}

#[test]
fn only_sensitive_requests_are_counted() {
    let mut run = Run::new();
    for _ in 0..200 {
        assert_eq!(
            run.api(&req("POST", "/v1/evm/tx/decode", BROWSER), &none())
                .action,
            Action::Pass
        );
        assert_eq!(
            run.api(&get("/v1/feedback/tok", &[]), &none()).action,
            Action::Pass
        );
    }
}

#[test]
fn key_misses_count_through_hit() {
    let mut state = State::default();
    let r = get("/v1/evm/tx/decode", &[]);
    let b = none();
    let mut n = 0;
    let mut id = || {
        n += 1;
        format!("sev_{n}")
    };
    let mut ctx = Ctx {
        surface: Surface::Api,
        bans: &b,
        now: T0,
        new_id: &mut id,
    };
    for _ in 0..KEY_MISS.limit {
        assert_eq!(
            hit(&r, &KEY_MISS, &mut state, &mut ctx).action,
            Action::Pass
        );
    }
    let v = hit(&r, &KEY_MISS, &mut state, &mut ctx);
    assert!(matches!(v.action, Action::Limit429 { .. }));
    assert_eq!(v.event.expect("event").signature_id, "burst-key-miss");
}

#[test]
fn events_never_hold_credentials() {
    let r = get(
        "/.env?token=abc&x=1",
        &[
            ("authorization", "Bearer snapfzz_live_abc"),
            ("cookie", "s=1"),
        ],
    );
    let e = Run::new().api(&r, &none()).event.expect("event");
    let text = serde_json::to_string(&e).expect("json");
    assert!(!text.contains("snapfzz_live_abc") && !text.contains("s=1") && !text.contains("abc&"));
    assert!(e.path.starts_with("/.env?token=[redacted]"));
}

#[test]
fn check_refuses_bad_events() {
    let mut e = Run::new()
        .api(&get("/.env", &[]), &none())
        .event
        .expect("event");
    assert!(e.check().is_ok());
    e.signature_id = "made-up".into();
    assert_eq!(e.check(), Err("signature"));
    e.signature_id = "dotenv".into();
    e.status = 200;
    assert_eq!(e.check(), Err("status"));
    e.status = 404;
    e.id = "sev_../x".into();
    assert_eq!(e.check(), Err("id"));
}
