//! The ban snapshot (ADR-033): the enforced list and the guard settings, as
//! the security Worker writes them to KV `KEYS` under [`KV_KEY`] after every
//! change. Edge Workers read it once per [`TTL_MS`] and hold it in isolate
//! memory, so a clean request costs a few set lookups and never waits on D1 or
//! the network once the copy is warm. Stale-while-revalidate: past the TTL the
//! last good copy keeps serving while one background refresh runs; a failed
//! load keeps the last good copy and is retried after [`RETRY_MS`]; a cold
//! isolate waits at most [`COLD_DEADLINE_MS`] and then fails open (no bans,
//! default settings; severe signatures are still refused).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::rc::Rc;

/// KV key of the snapshot in the `fnchain-keys` namespace. Only the security
/// Worker writes it.
pub const KV_KEY: &str = "security:snapshot";
pub const TTL_MS: i64 = 60_000;
pub const COLD_DEADLINE_MS: u64 = 300;
pub const RETRY_MS: i64 = 5_000;

/// The owner's switches. Stored in D1 `security_settings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Off by default: a severe signature answers 404. On: 403. Never writes a ban.
    #[serde(default)]
    pub hard_ban: bool,
    /// On by default: record watch events. Off: refuse only, record nothing.
    #[serde(default = "yes")]
    pub auto_watch: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hard_ban: false,
            auto_watch: true,
        }
    }
}

/// The snapshot as stored in KV. Emails are kept only as [`email_hash`], so
/// the copy every edge isolate holds names no person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BanList {
    #[serde(default)]
    pub v: u32,
    #[serde(default)]
    pub built_at: i64,
    #[serde(default)]
    pub ips: Vec<String>,
    #[serde(default)]
    pub fps: Vec<String>,
    #[serde(default)]
    pub emails: Vec<String>,
    #[serde(default)]
    pub email_domains: Vec<String>,
    #[serde(default)]
    pub accounts: Vec<String>,
    #[serde(default)]
    pub settings: Settings,
}

/// `hex(sha256("email:" + lower-case email))`.
pub fn email_hash(email: &str) -> String {
    let e = email.trim().to_lowercase();
    hex::encode(Sha256::digest(format!("email:{e}").as_bytes()))
}

/// The in-memory view used on the hot path.
#[derive(Debug, Default)]
pub struct Lookup {
    ips: HashSet<String>,
    fps: HashSet<String>,
    emails: HashSet<String>,
    domains: HashSet<String>,
    accounts: HashSet<String>,
    pub settings: Settings,
}

impl Lookup {
    pub fn new(list: BanList) -> Self {
        Lookup {
            ips: list.ips.into_iter().collect(),
            fps: list.fps.into_iter().collect(),
            emails: list.emails.into_iter().collect(),
            domains: list.email_domains.into_iter().collect(),
            accounts: list.accounts.into_iter().collect(),
            settings: list.settings,
        }
    }
    pub fn has_ip(&self, ip: &str) -> bool {
        self.ips.contains(ip)
    }
    pub fn has_fp(&self, fp: &str) -> bool {
        self.fps.contains(fp)
    }
    /// True when at least one fingerprint ban exists; otherwise the guard does
    /// not compute the fingerprint for ban checks.
    pub fn any_fp(&self) -> bool {
        !self.fps.is_empty()
    }
    pub fn has_account(&self, id: &str) -> bool {
        self.accounts.contains(id)
    }
    /// The email, its domain, or a parent domain of it is banned.
    pub fn has_email(&self, email: &str) -> bool {
        let e = email.trim().to_lowercase();
        if self.emails.contains(&email_hash(&e)) {
            return true;
        }
        let Some((_, mut domain)) = e.rsplit_once('@') else {
            return false;
        };
        loop {
            if self.domains.contains(domain) {
                return true;
            }
            match domain.split_once('.') {
                Some((_, rest)) if rest.contains('.') => domain = rest,
                _ => return false,
            }
        }
    }
}

/// What the edge should do to get a lookup now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// Use the copy as it is.
    Fresh,
    /// Use the copy; start one background refresh when `refresh`.
    Stale { refresh: bool },
    /// No copy yet: load and wait up to the cold deadline when `load`, else
    /// use the empty list (a load is running or failed a moment ago).
    Cold { load: bool },
}

/// Per-isolate state of the snapshot.
#[derive(Debug, Default)]
pub struct Cache {
    lookup: Option<Rc<Lookup>>,
    loaded_at: i64,
    failed_at: Option<i64>,
    inflight: bool,
}

impl Cache {
    pub fn plan(&self, now: i64) -> Plan {
        let may_try = !self.inflight && self.failed_at.is_none_or(|f| now - f >= RETRY_MS);
        match &self.lookup {
            Some(_) if now - self.loaded_at < TTL_MS => Plan::Fresh,
            Some(_) => Plan::Stale { refresh: may_try },
            None => Plan::Cold { load: may_try },
        }
    }
    /// The copy, or an empty lookup (fail open).
    pub fn current(&self) -> Rc<Lookup> {
        self.lookup.clone().unwrap_or_default()
    }
    pub fn start(&mut self) {
        self.inflight = true;
    }
    pub fn loaded(&mut self, list: BanList, now: i64) {
        self.lookup = Some(Rc::new(Lookup::new(list)));
        self.loaded_at = now;
        self.failed_at = None;
        self.inflight = false;
    }
    pub fn failed(&mut self, now: i64) {
        self.failed_at = Some(now);
        self.inflight = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> BanList {
        BanList {
            v: 1,
            ips: vec!["198.51.100.7".into()],
            fps: vec!["ab".repeat(16)],
            emails: vec![email_hash("Bad@Mail.localhost")],
            email_domains: vec!["spam.test".into()],
            accounts: vec!["acc_1".into()],
            ..BanList::default()
        }
    }

    #[test]
    fn lookup_answers_each_kind() {
        let l = Lookup::new(list());
        assert!(l.has_ip("198.51.100.7") && !l.has_ip("198.51.100.8"));
        assert!(l.any_fp() && l.has_fp(&"ab".repeat(16)));
        assert!(l.has_email(" bad@mail.LOCALHOST "));
        assert!(!l.has_email("good@mail.localhost"));
        assert!(l.has_email("x@spam.test"));
        assert!(
            l.has_email("x@mail.spam.test"),
            "a subdomain of a banned domain"
        );
        assert!(!l.has_email("x@notspam.test"));
        assert!(!l.has_email("not-an-email"));
        assert!(l.has_account("acc_1") && !l.has_account("acc_2"));
        assert!(!Lookup::default().any_fp());
    }

    #[test]
    fn snapshot_json_round_trip_and_defaults() {
        let text = serde_json::to_string(&list()).expect("json");
        assert_eq!(
            serde_json::from_str::<BanList>(&text).expect("parse"),
            list()
        );
        let empty: BanList = serde_json::from_str("{}").expect("parse");
        assert_eq!(empty.settings, Settings::default());
        let s: Settings = serde_json::from_str(r#"{"hard_ban":true}"#).expect("parse");
        assert!(s.hard_ban && s.auto_watch);
    }

    #[test]
    fn cache_plans_fresh_stale_cold_and_backoff() {
        let mut c = Cache::default();
        assert_eq!(c.plan(0), Plan::Cold { load: true });
        c.start();
        assert_eq!(c.plan(0), Plan::Cold { load: false }, "one load at a time");
        c.failed(0);
        assert_eq!(
            c.plan(1_000),
            Plan::Cold { load: false },
            "retry after RETRY_MS"
        );
        assert_eq!(c.plan(RETRY_MS), Plan::Cold { load: true });
        assert!(!c.current().has_ip("198.51.100.7"), "fails open");
        c.start();
        c.loaded(list(), 10_000);
        assert_eq!(c.plan(10_000 + TTL_MS - 1), Plan::Fresh);
        assert_eq!(c.plan(10_000 + TTL_MS), Plan::Stale { refresh: true });
        c.start();
        assert_eq!(c.plan(10_000 + TTL_MS), Plan::Stale { refresh: false });
        c.failed(10_000 + TTL_MS);
        assert!(
            c.current().has_ip("198.51.100.7"),
            "a failed refresh keeps the last good copy"
        );
    }
}
