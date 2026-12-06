//! Snapfzz's own edge security layer (ADR-033), ported from the bagaofficial
//! guard as th.legal runs it. No Cloudflare WAF and no Cloudflare security
//! product: every public Worker runs [`guard::decide`] first.
//!
//! Policy:
//! - normal traffic passes untouched and is never recorded;
//! - a severe path signature is refused (404, or 403 when the owner's hard-ban
//!   switch is on) and recorded as a watch event;
//! - a per-address burst on a sensitive endpoint answers 429 and records one
//!   watch event per window;
//! - an active ban (address, or a fingerprint that is not browser-like) answers
//!   403 and is not reported again;
//! - the guard never writes a ban: bans are the owner's manual action;
//! - a cross-site request is never grounds for action.
//!
//! Pure: the Worker supplies the request, the clock, the ban snapshot and the
//! random ids. The edge glue is `snapfzz-security-edge`.

pub mod bans;
pub mod burst;
pub mod errors;
pub mod event;
pub mod fingerprint;
pub mod guard;
pub mod normalise;
pub mod signatures;
pub mod snapshot;

use serde::{Deserialize, Serialize};

pub const DOMAIN: &str = "security";

/// The public host a request reached. Recorded with each event, and it picks
/// the burst rules that apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    /// `api.snapfzz.com` (gateway).
    Api,
    /// `mcp.snapfzz.com`.
    Mcp,
    /// `auth.snapfzz.com` (identity).
    Auth,
    /// `billing.snapfzz.com`.
    Billing,
    /// `usage.snapfzz.com`.
    Usage,
    /// `status.snapfzz.com`.
    Status,
    /// `snapfzz.com` and `platform.snapfzz.com` (the Next.js app).
    Web,
}

impl Surface {
    pub const ALL: [Surface; 7] = [
        Surface::Api,
        Surface::Mcp,
        Surface::Auth,
        Surface::Billing,
        Surface::Usage,
        Surface::Status,
        Surface::Web,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Surface::Api => "api",
            Surface::Mcp => "mcp",
            Surface::Auth => "auth",
            Surface::Billing => "billing",
            Surface::Usage => "usage",
            Surface::Status => "status",
            Surface::Web => "web",
        }
    }

    pub fn parse(s: &str) -> Option<Surface> {
        Surface::ALL.into_iter().find(|x| x.as_str() == s)
    }
}
