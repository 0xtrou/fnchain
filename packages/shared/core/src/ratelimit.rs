//! Fixed-window counters for the limits that are per caller rather than per
//! account (sign-in links per IP, client registrations per IP). The Worker keeps
//! the count in KV under [`key`]; this module only decides names and windows, so
//! it is tested natively.
//!
//! KV is eventually consistent and a read-then-write is not atomic, so these
//! are soft limits: they stop floods, they are not exact accounting.

use sha2::{Digest, Sha256};

/// The window a time falls in and how many seconds remain in it.
pub fn window(now_ms: i64, window_s: i64) -> (i64, i64) {
    let w = (window_s * 1000).max(1000);
    let index = now_ms.div_euclid(w);
    let remaining_ms = w - now_ms.rem_euclid(w);
    (index, (remaining_ms + 999) / 1000)
}

/// KV key for a counter: `rl:<name>:<hash of who>:<window>`. The caller is
/// hashed so an address is never stored.
pub fn key(name: &str, who: &str, window_index: i64) -> String {
    let h = hex::encode(Sha256::digest(who.as_bytes()));
    format!("rl:{name}:{}:{window_index}", &h[..16])
}

/// Whether one more hit fits under `limit`.
pub fn allows(count: i64, limit: i64) -> bool {
    count < limit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_roll_over() {
        assert_eq!(window(0, 3600), (0, 3600));
        assert_eq!(window(3_599_999, 3600), (0, 1));
        assert_eq!(window(3_600_000, 3600), (1, 3600));
        let (i, left) = window(5_000_000, 3600);
        assert_eq!((i, left), (1, 2200));
    }

    #[test]
    fn keys_hide_the_caller_and_differ_per_window_and_name() {
        let a = key("link-ip", "203.0.113.9", 7);
        assert!(!a.contains("203.0.113.9"));
        assert_ne!(a, key("link-ip", "203.0.113.9", 8));
        assert_ne!(a, key("dcr-ip", "203.0.113.9", 7));
        assert_ne!(a, key("link-ip", "203.0.113.10", 7));
        assert_eq!(a, key("link-ip", "203.0.113.9", 7));
    }

    #[test]
    fn limit_is_inclusive_of_the_nth_hit() {
        assert!(allows(0, 3) && allows(2, 3));
        assert!(!allows(3, 3) && !allows(4, 3));
    }
}
