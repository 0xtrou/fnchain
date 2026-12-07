//! Each signed request works once (ADR-047). The host remembers the nonce of every request whose
//! signature checked until its timestamp leaves the window, so a captured request sent again
//! inside the window is refused. One process serves the VPS, so memory is enough: a restart
//! forgets the nonces, and a request older than the window is refused by its timestamp anyway.
//!
//! Only requests with a valid signature are remembered, so the set grows with real traffic, not
//! with what an attacker sends. It is capped; when full of live nonces the host refuses new
//! requests (they are retryable on the Worker side) rather than forget one early.

use snapfzz_shared_core::internal::MAX_SKEW_MS;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Nonces held at most: about 830 requests a second for the whole two-minute span.
pub const MAX_NONCES: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    First,
    Again,
    Full,
}

#[derive(Default)]
pub struct Nonces {
    /// Nonce → the timestamp it was signed with.
    seen: Mutex<HashMap<String, i64>>,
}

impl Nonces {
    /// Record `nonce`, signed at `ts`, at time `now`. `Again` when it was already used.
    pub fn record(&self, nonce: &str, ts: i64, now: i64, cap: usize) -> Seen {
        let Ok(mut seen) = self.seen.lock() else {
            return Seen::Full;
        };
        if seen.contains_key(nonce) {
            return Seen::Again;
        }
        if seen.len() >= cap {
            // A nonce whose timestamp left the window can go: its request is refused as stale.
            seen.retain(|_, t| (now - *t).abs() <= MAX_SKEW_MS);
            if seen.len() >= cap {
                return Seen::Full;
            }
        }
        seen.insert(nonce.to_string(), ts);
        Seen::First
    }

    pub fn len(&self) -> usize {
        self.seen.lock().map(|s| s.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The nonces of this process.
pub fn shared() -> &'static Nonces {
    static N: OnceLock<Nonces> = OnceLock::new();
    N.get_or_init(Nonces::default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nonce_works_once() {
        let n = Nonces::default();
        assert_eq!(n.record("a", 1_000, 1_000, 10), Seen::First);
        assert_eq!(n.record("a", 1_000, 2_000, 10), Seen::Again);
        assert_eq!(n.record("b", 1_000, 2_000, 10), Seen::First);
        assert_eq!(n.len(), 2);
    }

    #[test]
    fn a_full_set_drops_only_nonces_out_of_the_window() {
        let n = Nonces::default();
        assert_eq!(n.record("old", 0, 0, 2), Seen::First);
        assert_eq!(n.record("live", 50_000, 50_000, 2), Seen::First);
        // Full, and both are still inside the window: refuse rather than forget.
        assert_eq!(n.record("new", 50_000, 50_000, 2), Seen::Full);
        // Later "old" leaves the window and makes room; "live" is kept.
        let later = MAX_SKEW_MS + 1;
        assert_eq!(n.record("new", later, later, 2), Seen::First);
        assert_eq!(n.record("live", 50_000, later, 2), Seen::Again);
    }
}
