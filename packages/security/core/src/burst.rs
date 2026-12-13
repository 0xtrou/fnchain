//! Per-address bursts on the sensitive endpoints (ADR-033). Counted in isolate
//! memory, so the limit is approximate by design: it stops floods from one
//! address, it is not exact accounting. Replaces the Cloudflare Workers Rate
//! Limiting bindings (MEM-028, MEM-029).
//!
//! Only requests that are never legitimate at volume are counted: sign-in and
//! app registration, feedback submits, and lookups of keys nobody issued.
//! Valid keys are never counted, so a busy account behind one address is not
//! throttled.

use crate::Surface;
use std::collections::HashMap;

/// One rule: a stable id (stored with the event), a label and its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub id: &'static str,
    pub label: &'static str,
    /// Requests allowed in one window; the next one is refused.
    pub limit: u32,
    pub window_ms: i64,
}

pub const SIGN_IN: Rule = Rule {
    id: "burst-sign-in",
    label: "Burst on sign-in endpoints (magic link, verify, social, passkey)",
    limit: 20,
    window_ms: 60_000,
};
pub const OAUTH: Rule = Rule {
    id: "burst-oauth",
    label: "Burst on OAuth app registration and token endpoints",
    limit: 30,
    window_ms: 60_000,
};
pub const FEEDBACK: Rule = Rule {
    id: "burst-feedback",
    label: "Burst of feedback submits",
    limit: 20,
    window_ms: 60_000,
};
/// `GET /v1/search` needs no key, so one address is bounded here.
pub const SEARCH: Rule = Rule {
    id: "burst-search",
    label: "Burst of keyless API searches",
    limit: 120,
    window_ms: 60_000,
};
/// Counted by the gateway and the MCP Worker after the key cache missed, not
/// from the path: see `fnchain-security-edge`.
pub const KEY_MISS: Rule = Rule {
    id: "burst-key-miss",
    label: "Burst of lookups for keys the cache does not know",
    limit: 60,
    window_ms: 60_000,
};

pub const ALL: [Rule; 5] = [SIGN_IN, OAUTH, FEEDBACK, SEARCH, KEY_MISS];

/// The rule a request counts against, from its surface, method and path.
pub fn rule_of(surface: Surface, method: &str, path: &str) -> Option<Rule> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let post = method.eq_ignore_ascii_case("POST");
    let get = method.eq_ignore_ascii_case("GET");
    match (surface, parts.as_slice()) {
        (Surface::Auth, ["v1", "auth", "magic-link" | "verify"]) if post => Some(SIGN_IN),
        (Surface::Auth, ["v1", "auth", "passkey", "options" | "verify"]) if post => Some(SIGN_IN),
        (Surface::Auth, ["v1", "auth", "social", _, "start"]) if get => Some(SIGN_IN),
        (Surface::Auth, ["oauth", "register" | "token"]) if post => Some(OAUTH),
        (Surface::Api, ["v1", "feedback", token]) if post && *token != "tickets" => Some(FEEDBACK),
        (Surface::Api, ["v1", "search"]) if get => Some(SEARCH),
        _ => None,
    }
}

/// Entries kept per isolate before old ones are dropped.
pub const MEMORY_LIMIT: usize = 5_000;

#[derive(Debug, Clone, Copy)]
struct Window {
    start: i64,
    count: u32,
    reported: bool,
    window_ms: i64,
}

/// What one more hit gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Allowed,
    /// Over the limit; `first` is true once per window, when the event is due.
    Refused {
        first: bool,
        retry_after_s: i64,
    },
}

/// The per-isolate counters, keyed by address and rule.
#[derive(Debug, Default)]
pub struct Counters {
    windows: HashMap<String, Window>,
}

impl Counters {
    pub fn hit(&mut self, ip: &str, rule: &Rule, now: i64) -> Hit {
        let key = format!("{ip}|{}", rule.id);
        let w = self
            .windows
            .entry(key)
            .and_modify(|w| {
                if now - w.start >= w.window_ms {
                    *w = Window {
                        start: now,
                        count: 0,
                        reported: false,
                        window_ms: rule.window_ms,
                    };
                }
            })
            .or_insert(Window {
                start: now,
                count: 0,
                reported: false,
                window_ms: rule.window_ms,
            });
        w.count = w.count.saturating_add(1);
        let out = if w.count > rule.limit {
            let first = !w.reported;
            w.reported = true;
            let left_ms = (w.start + w.window_ms - now).max(1_000);
            Hit::Refused {
                first,
                retry_after_s: (left_ms + 999) / 1_000,
            }
        } else {
            Hit::Allowed
        };
        if self.windows.len() > MEMORY_LIMIT {
            self.windows.retain(|_, w| now - w.start < w.window_ms);
            if self.windows.len() > MEMORY_LIMIT {
                self.windows.clear();
            }
        }
        out
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }
}

/// An address's repeat of the same probe inside this window is refused again
/// but recorded once.
pub const EVENT_DEDUPE_MS: i64 = 60_000;

/// Which (address, signature) pairs were recorded recently.
#[derive(Debug, Default)]
pub struct Dedupe {
    until: HashMap<String, i64>,
}

impl Dedupe {
    /// True when the pair was not recorded inside the window; marks it recorded.
    pub fn first_in_window(&mut self, ip: &str, id: &str, now: i64) -> bool {
        let key = format!("{ip}|{id}");
        if self.until.get(&key).is_some_and(|u| *u > now) {
            return false;
        }
        self.until.insert(key, now + EVENT_DEDUPE_MS);
        if self.until.len() > MEMORY_LIMIT {
            self.until.retain(|_, u| *u > now);
            if self.until.len() > MEMORY_LIMIT {
                self.until.clear();
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_cover_only_sensitive_endpoints() {
        assert_eq!(
            rule_of(Surface::Auth, "POST", "/v1/auth/magic-link"),
            Some(SIGN_IN)
        );
        assert_eq!(
            rule_of(Surface::Auth, "POST", "/v1/auth/verify"),
            Some(SIGN_IN)
        );
        assert_eq!(
            rule_of(Surface::Auth, "GET", "/v1/auth/social/google/start"),
            Some(SIGN_IN)
        );
        assert_eq!(
            rule_of(Surface::Auth, "POST", "/v1/auth/passkey/verify"),
            Some(SIGN_IN)
        );
        assert_eq!(
            rule_of(Surface::Auth, "POST", "/oauth/register"),
            Some(OAUTH)
        );
        assert_eq!(rule_of(Surface::Auth, "POST", "/oauth/token"), Some(OAUTH));
        assert_eq!(
            rule_of(Surface::Api, "POST", "/v1/feedback/abc.def"),
            Some(FEEDBACK)
        );
        assert_eq!(rule_of(Surface::Api, "GET", "/v1/feedback/abc.def"), None);
        assert_eq!(rule_of(Surface::Api, "POST", "/v1/feedback/tickets"), None);
        assert_eq!(rule_of(Surface::Api, "GET", "/v1/search"), Some(SEARCH));
        assert_eq!(rule_of(Surface::Mcp, "GET", "/v1/search"), None);
        assert_eq!(
            rule_of(Surface::Auth, "GET", "/v1/auth/social/google/callback"),
            None
        );
        assert_eq!(rule_of(Surface::Auth, "GET", "/v1/me"), None);
        assert_eq!(rule_of(Surface::Api, "POST", "/v1/evm/tx/decode"), None);
        assert_eq!(
            rule_of(Surface::Billing, "POST", "/v1/webhooks/polar"),
            None
        );
        assert_eq!(rule_of(Surface::Api, "POST", "/v1/auth/magic-link"), None);
    }

    #[test]
    fn counts_per_address_and_window() {
        let mut c = Counters::default();
        let now = 1_800_000_000_000;
        for _ in 0..SIGN_IN.limit {
            assert_eq!(c.hit("198.51.100.7", &SIGN_IN, now), Hit::Allowed);
        }
        assert_eq!(
            c.hit("198.51.100.7", &SIGN_IN, now + 10_000),
            Hit::Refused {
                first: true,
                retry_after_s: 50
            }
        );
        assert!(matches!(
            c.hit("198.51.100.7", &SIGN_IN, now + 10_000),
            Hit::Refused { first: false, .. }
        ));
        assert_eq!(
            c.hit("198.51.100.8", &SIGN_IN, now),
            Hit::Allowed,
            "another address"
        );
        assert_eq!(
            c.hit("198.51.100.7", &OAUTH, now),
            Hit::Allowed,
            "another rule"
        );
        assert_eq!(
            c.hit("198.51.100.7", &SIGN_IN, now + 60_000),
            Hit::Allowed,
            "next window"
        );
    }

    #[test]
    fn memory_stays_bounded() {
        let mut c = Counters::default();
        for i in 0..(MEMORY_LIMIT + 10) {
            c.hit(&format!("10.0.{}.{}", i / 256, i % 256), &KEY_MISS, 0);
        }
        assert!(c.len() <= MEMORY_LIMIT);
        let mut d = Dedupe::default();
        for i in 0..(MEMORY_LIMIT + 10) {
            d.first_in_window(&format!("ip{i}"), "dotenv", 0);
        }
        assert!(d.until.len() <= MEMORY_LIMIT);
    }

    #[test]
    fn dedupe_once_per_window() {
        let mut d = Dedupe::default();
        assert!(d.first_in_window("a", "dotenv", 0));
        assert!(!d.first_in_window("a", "dotenv", 59_999));
        assert!(d.first_in_window("a", "vcs", 1));
        assert!(d.first_in_window("a", "dotenv", 60_000));
    }
}
