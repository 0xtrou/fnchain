//! Bans and the admin queries over bans and events (ADR-033). Bans are the
//! owner's manual action, made from the Odoo admin through the security
//! Worker; the guard never writes one. Kinds follow the seitrace-workspace
//! blacklist (by type, with a note and who created it), extended to what an
//! edge can match.

use crate::fingerprint::is_fp;
use crate::snapshot::{BanList, Settings, email_hash};
use fnchain_shared_core::ApiError;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BanKind {
    /// A client address (IPv4 or IPv6, as `CF-Connecting-IP` shows it).
    Ip,
    /// A fingerprint id; enforced only for clients that are not browser-like.
    Fp,
    /// One email address: sign-in is refused.
    Email,
    /// Every email at a domain and its subdomains: sign-in is refused.
    EmailDomain,
    /// One account id: sign-in, API calls and MCP are refused.
    Account,
}

impl BanKind {
    pub const ALL: [BanKind; 5] = [
        BanKind::Ip,
        BanKind::Fp,
        BanKind::Email,
        BanKind::EmailDomain,
        BanKind::Account,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            BanKind::Ip => "ip",
            BanKind::Fp => "fp",
            BanKind::Email => "email",
            BanKind::EmailDomain => "email_domain",
            BanKind::Account => "account",
        }
    }

    pub fn parse(s: &str) -> Option<BanKind> {
        BanKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

fn is_ip(s: &str) -> bool {
    s.parse::<std::net::IpAddr>().is_ok()
}

fn is_domain(s: &str) -> bool {
    s.len() <= 253
        && s.contains('.')
        && s.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

/// The value as stored, or why it is not valid for the kind.
pub fn normalize_value(kind: BanKind, raw: &str) -> Result<String, ApiError> {
    let v = raw.trim();
    let bad = |m: &str| Err(ApiError::invalid("value", m));
    match kind {
        BanKind::Ip => match v.parse::<std::net::IpAddr>() {
            Ok(ip) => Ok(ip.to_string()),
            Err(_) => bad("Send an IPv4 or IPv6 address."),
        },
        BanKind::Fp => {
            let f = v.to_ascii_lowercase();
            if is_fp(&f) {
                Ok(f)
            } else {
                bad("A fingerprint is 32 hex characters.")
            }
        }
        BanKind::Email => {
            let e = v.to_lowercase();
            match e.rsplit_once('@') {
                Some((local, domain))
                    if !local.is_empty() && is_domain(domain) && e.len() <= 254 =>
                {
                    Ok(e)
                }
                _ => bad("Send one email address."),
            }
        }
        BanKind::EmailDomain => {
            let d = v.trim_start_matches('@').to_ascii_lowercase();
            if is_domain(&d) {
                Ok(d)
            } else {
                bad("Send a domain name: the part after @ in an email address.")
            }
        }
        BanKind::Account => {
            let ok = v.starts_with("acc_")
                && v.len() <= 64
                && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if ok {
                Ok(v.to_string())
            } else {
                bad("Send an account id (acc_…).")
            }
        }
    }
}

/// `POST /v1/admin/security/bans`.
#[derive(Debug, Deserialize)]
pub struct NewBan {
    pub kind: String,
    pub value: String,
    #[serde(default)]
    pub note: Option<String>,
    pub created_by: String,
}

pub const MAX_NOTE: usize = 1_000;
pub const MAX_ACTOR: usize = 100;

/// A checked new ban: kind, stored value, note, author.
pub fn check_new(b: &NewBan) -> Result<(BanKind, String, Option<String>, String), ApiError> {
    let kind = BanKind::parse(&b.kind).ok_or_else(|| {
        ApiError::invalid("kind", "Kind is ip, fp, email, email_domain or account.")
    })?;
    let value = normalize_value(kind, &b.value)?;
    let note = b.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
    if note.is_some_and(|n| n.chars().count() > MAX_NOTE) {
        return Err(ApiError::invalid(
            "note",
            "A note is at most 1,000 characters.",
        ));
    }
    let by = b.created_by.trim();
    if by.is_empty() || by.chars().count() > MAX_ACTOR {
        return Err(ApiError::invalid(
            "created_by",
            "Name who adds the ban (at most 100 characters).",
        ));
    }
    Ok((kind, value, note.map(str::to_string), by.to_string()))
}

/// A row of `security_bans`.
#[derive(Debug, Clone, Deserialize)]
pub struct BanRow {
    pub id: String,
    pub kind: String,
    pub value: String,
    pub note: Option<String>,
    pub created_by: String,
    pub created_at: i64,
}

impl BanRow {
    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "kind": self.kind, "value": self.value, "note": self.note,
                "created_by": self.created_by, "created_at": self.created_at })
    }
}

/// `(kind, value)` pairs from D1 into the snapshot. Emails become hashes.
pub fn build_snapshot(rows: &[(String, String)], settings: Settings, now: i64) -> BanList {
    let mut list = BanList {
        v: 1,
        built_at: now,
        settings,
        ..BanList::default()
    };
    for (kind, value) in rows {
        match BanKind::parse(kind) {
            Some(BanKind::Ip) if is_ip(value) => list.ips.push(value.clone()),
            Some(BanKind::Fp) => list.fps.push(value.clone()),
            Some(BanKind::Email) => list.emails.push(email_hash(value)),
            Some(BanKind::EmailDomain) => list.email_domains.push(value.clone()),
            Some(BanKind::Account) => list.accounts.push(value.clone()),
            _ => {}
        }
    }
    list
}

/// `PUT /v1/admin/security/settings`: fields left out keep their value.
#[derive(Debug, Deserialize)]
pub struct SettingsUpdate {
    #[serde(default)]
    pub hard_ban: Option<bool>,
    #[serde(default)]
    pub auto_watch: Option<bool>,
    pub updated_by: String,
}

/// Page size for the admin lists: default 50, at most 200.
pub fn page_limit(raw: Option<&str>) -> i64 {
    raw.and_then(|l| l.parse::<i64>().ok())
        .map_or(50, |l| l.clamp(1, 200))
}

/// A list cursor: `<created_at>.<id>` of the last row of the previous page.
pub fn parse_cursor(raw: Option<&str>) -> Result<(i64, String), ApiError> {
    match raw.filter(|c| !c.is_empty()) {
        None => Ok((-1, String::new())),
        Some(c) => {
            let bad = || ApiError::invalid("cursor", "Use next_cursor from the previous page.");
            let (t, id) = c.split_once('.').ok_or_else(bad)?;
            let t = t.parse::<i64>().map_err(|_| bad())?;
            if id.len() > 64 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err(bad());
            }
            Ok((t, id.to_string()))
        }
    }
}

pub fn cursor_of(created_at: i64, id: &str) -> String {
    format!("{created_at}.{id}")
}

/// The one filter an event list may have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventFilter {
    All,
    Ip(String),
    Fp(String),
    Signature(String),
}

/// `ip`, `fp` or `signature`; at most one.
pub fn event_filter(
    ip: Option<String>,
    fp: Option<String>,
    signature: Option<String>,
) -> Result<EventFilter, ApiError> {
    let given = [&ip, &fp, &signature]
        .iter()
        .filter(|x| x.is_some())
        .count();
    if given > 1 {
        return Err(ApiError::invalid(
            "filter",
            "Filter by one of ip, fp or signature.",
        ));
    }
    Ok(match (ip, fp, signature) {
        (Some(ip), _, _) => EventFilter::Ip(normalize_value(BanKind::Ip, &ip)?),
        (_, Some(fp), _) => EventFilter::Fp(normalize_value(BanKind::Fp, &fp)?),
        (_, _, Some(s)) if s.len() <= 64 => EventFilter::Signature(s),
        (_, _, Some(_)) => return Err(ApiError::invalid("signature", "Unknown signature.")),
        _ => EventFilter::All,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_checked_and_normalized() {
        assert_eq!(
            normalize_value(BanKind::Ip, " 198.51.100.7 ")
                .ok()
                .as_deref(),
            Some("198.51.100.7")
        );
        assert_eq!(
            normalize_value(BanKind::Ip, "2001:DB8::1").ok().as_deref(),
            Some("2001:db8::1")
        );
        assert!(normalize_value(BanKind::Ip, "1.2.3").is_err());
        assert!(normalize_value(BanKind::Fp, &"AB".repeat(16)).is_ok());
        assert!(normalize_value(BanKind::Fp, "abc").is_err());
        assert_eq!(
            normalize_value(BanKind::Email, "Bad@Mail.LOCALHOST")
                .ok()
                .as_deref(),
            Some("bad@mail.localhost")
        );
        assert!(normalize_value(BanKind::Email, "nope").is_err());
        assert_eq!(
            normalize_value(BanKind::EmailDomain, "@Spam.Test")
                .ok()
                .as_deref(),
            Some("spam.test")
        );
        assert!(normalize_value(BanKind::EmailDomain, "localhost").is_err());
        assert!(normalize_value(BanKind::Account, "acc_01J").is_ok());
        assert!(normalize_value(BanKind::Account, "acc_1;drop").is_err());
    }

    #[test]
    fn new_bans_need_a_kind_and_an_author() {
        let b = |kind: &str, by: &str| NewBan {
            kind: kind.into(),
            value: "198.51.100.7".into(),
            note: Some("  ".into()),
            created_by: by.into(),
        };
        let (k, v, note, by) = check_new(&b("ip", "Founder")).expect("valid");
        assert_eq!(
            (k, v.as_str(), note, by.as_str()),
            (BanKind::Ip, "198.51.100.7", None, "Founder")
        );
        assert!(check_new(&b("cidr", "x")).is_err());
        assert!(check_new(&b("ip", " ")).is_err());
    }

    #[test]
    fn snapshot_hashes_emails() {
        let rows = vec![
            ("ip".to_string(), "198.51.100.7".to_string()),
            ("email".to_string(), "bad@mail.localhost".to_string()),
            ("email_domain".to_string(), "spam.test".to_string()),
            ("account".to_string(), "acc_1".to_string()),
            ("fp".to_string(), "ab".repeat(16)),
            ("unknown".to_string(), "x".to_string()),
        ];
        let s = build_snapshot(&rows, Settings::default(), 5);
        assert_eq!(s.ips, ["198.51.100.7"]);
        assert_eq!(s.emails, [email_hash("bad@mail.localhost")]);
        assert!(
            !serde_json::to_string(&s)
                .expect("json")
                .contains("bad@mail.localhost")
        );
        assert_eq!(
            (
                s.email_domains.len(),
                s.accounts.len(),
                s.fps.len(),
                s.built_at
            ),
            (1, 1, 1, 5)
        );
    }

    #[test]
    fn cursors_limits_and_filters() {
        assert_eq!(parse_cursor(None).ok(), Some((-1, String::new())));
        assert_eq!(
            parse_cursor(Some("5.ban_x")).ok(),
            Some((5, "ban_x".to_string()))
        );
        assert!(parse_cursor(Some("x.y")).is_err());
        assert!(parse_cursor(Some("5.a'b")).is_err());
        assert_eq!(cursor_of(5, "ban_x"), "5.ban_x");
        assert_eq!(
            (
                page_limit(None),
                page_limit(Some("999")),
                page_limit(Some("0"))
            ),
            (50, 200, 1)
        );
        assert_eq!(event_filter(None, None, None).ok(), Some(EventFilter::All));
        assert!(event_filter(Some("1.2.3.4".into()), Some("x".into()), None).is_err());
        assert_eq!(
            event_filter(None, None, Some("dotenv".into())).ok(),
            Some(EventFilter::Signature("dotenv".into()))
        );
    }
}
