//! The edge guard's decision table (ADR-033). Runs first on every public
//! Worker. Hot path for a clean request: a few string checks and set lookups on
//! the in-memory snapshot; nothing is awaited and nothing is recorded.
//!
//! | Request | Answer |
//! |---|---|
//! | active ban (address, or a fingerprint that is not browser-like) | 403 `security.banned`, not reported again |
//! | severe signature, cross-site or hard ban off | 404 `route_not_found` + watch event |
//! | severe signature, hard ban on, same-site | 403 `security.refused` + watch event |
//! | burst on a sensitive endpoint | 429 `security.too_many_requests` + one watch event per window |
//! | anything else | pass, untouched, never recorded |
//!
//! The guard never writes a ban. The edge glue fails open when the snapshot
//! or the report fails; a severe signature is still refused.

use crate::burst::{self, Counters, Dedupe, Hit, Rule};
use crate::event::{EventKind, SecurityEvent, redacted_headers, redacted_path};
use crate::fingerprint::{self, Fingerprint, Network, Tls};
use crate::signatures;
use crate::snapshot::Lookup;
use crate::{Surface, normalise};

/// What the guard sees of one request.
#[derive(Debug, Clone, Default)]
pub struct Inbound {
    pub method: String,
    /// The URL exactly as received.
    pub url: String,
    /// `CF-Connecting-IP`. `None` in local dev and on service-binding calls:
    /// such requests are never banned, counted or recorded.
    pub ip: Option<String>,
    pub headers: Vec<(String, String)>,
    pub tls: Tls,
    pub network: Network,
}

impl Inbound {
    fn header(&self, name: &str) -> Option<&str> {
        fingerprint::header(&self.headers, name)
    }
    /// Another site made a browser send this (a hidden image pointing at
    /// `/.env` on a page someone opened): never grounds for action.
    pub fn cross_site(&self) -> bool {
        self.header("sec-fetch-site") == Some("cross-site")
    }
    pub fn fingerprint(&self) -> Fingerprint {
        fingerprint::fingerprint(&self.headers, &self.tls)
    }
    fn path_and_query(&self) -> (String, Option<String>) {
        let (target, path) = normalise::split_url(&self.url).unwrap_or(("", ""));
        let query = target.split_once('?').map(|(_, q)| q.to_string());
        (path.to_string(), query)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pass,
    /// Severe signature: looks like any unknown path.
    Refuse404,
    /// Severe signature with the hard-ban switch on.
    Refuse403,
    /// Active ban.
    Banned403,
    Limit429 {
        retry_after_s: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub action: Action,
    /// Present when the request must be recorded: never for a pass and never
    /// for an active ban.
    pub event: Option<SecurityEvent>,
}

impl Verdict {
    fn of(action: Action) -> Self {
        Verdict {
            action,
            event: None,
        }
    }
}

/// Per-isolate memory of the guard.
#[derive(Debug, Default)]
pub struct State {
    pub counters: Counters,
    pub dedupe: Dedupe,
}

/// Everything `decide` needs besides the request.
pub struct Ctx<'a> {
    pub surface: Surface,
    pub bans: &'a Lookup,
    pub now: i64,
    /// A new event id (`sev_…`), called only when an event is built.
    pub new_id: &'a mut dyn FnMut() -> String,
}

fn build_event(
    req: &Inbound,
    ctx: &mut Ctx,
    ip: &str,
    kind: EventKind,
    (id, label): (&str, &str),
    status: u16,
) -> SecurityEvent {
    let fp = req.fingerprint();
    let cross_site = req.cross_site();
    let (path, query) = req.path_and_query();
    SecurityEvent {
        v: 1,
        id: (ctx.new_id)(),
        at: ctx.now,
        surface: ctx.surface,
        kind,
        signature_id: id.to_string(),
        signature_label: label.to_string(),
        ip: ip.to_string(),
        fp: fp.fp,
        browser_like: fp.browser_like,
        components: fp.components,
        network: req.network.clone(),
        ban_candidate: !fp.browser_like && !cross_site,
        cross_site,
        method: snapfzz_shared_core::exchange::method(&req.method),
        path: redacted_path(&path, query.as_deref()),
        headers: redacted_headers(&req.headers),
        status,
    }
}

/// An active ban on the address or the (non-browser-like) fingerprint.
pub fn banned(req: &Inbound, bans: &Lookup) -> bool {
    if req.ip.as_deref().is_some_and(|ip| bans.has_ip(ip)) {
        return true;
    }
    if bans.any_fp() {
        let fp = req.fingerprint();
        return !fp.browser_like && bans.has_fp(&fp.fp);
    }
    false
}

/// One hit of `rule` for the request's address: 429 past the limit, with an
/// event the first time in the window. The guard calls it for path rules; the
/// gateway and the MCP Worker call it through the edge glue for key misses.
pub fn hit(req: &Inbound, rule: &Rule, state: &mut State, ctx: &mut Ctx) -> Verdict {
    let Some(ip) = req.ip.clone() else {
        return Verdict::of(Action::Pass);
    };
    match state.counters.hit(&ip, rule, ctx.now) {
        Hit::Allowed => Verdict::of(Action::Pass),
        Hit::Refused {
            first,
            retry_after_s,
        } => {
            let event = (first && ctx.bans.settings.auto_watch)
                .then(|| build_event(req, ctx, &ip, EventKind::Burst, (rule.id, rule.label), 429));
            Verdict {
                action: Action::Limit429 { retry_after_s },
                event,
            }
        }
    }
}

pub fn decide(req: &Inbound, state: &mut State, ctx: &mut Ctx) -> Verdict {
    // 1. Active ban: refused first, never recorded again.
    if banned(req, ctx.bans) {
        return Verdict::of(Action::Banned403);
    }
    // 2. Severe signature.
    if let Some(sig) = signatures::match_severe(&req.url) {
        let cross_site = req.cross_site();
        let hard = ctx.bans.settings.hard_ban && !cross_site;
        let (action, status) = if hard {
            (Action::Refuse403, 403)
        } else {
            (Action::Refuse404, 404)
        };
        let event = match req.ip.as_deref() {
            Some(ip)
                if ctx.bans.settings.auto_watch
                    && state.dedupe.first_in_window(ip, sig.id, ctx.now) =>
            {
                Some(build_event(
                    req,
                    ctx,
                    ip,
                    EventKind::Severe,
                    (sig.id, sig.label),
                    status,
                ))
            }
            _ => None,
        };
        return Verdict { action, event };
    }
    // 3. Burst on a sensitive endpoint.
    let (path, _) = req.path_and_query();
    match burst::rule_of(ctx.surface, &req.method, &path) {
        Some(rule) => hit(req, &rule, state, ctx),
        None => Verdict::of(Action::Pass),
    }
}

#[cfg(test)]
#[path = "guard_tests.rs"]
mod tests;
