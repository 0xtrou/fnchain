//! Device authorization grant (RFC 8628) for `fnchain auth login`: the CLI shows
//! a short code, the person enters it on the website while signed in, and the
//! CLI polls the token endpoint until the person allows or denies it (ADR-038).

use fnchain_shared_core::ids;

/// RFC 8628 `grant_type` for polling the token endpoint.
pub const GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// A code pair lives 15 minutes.
pub const TTL_MS: i64 = 15 * 60 * 1000;
/// The CLI waits this long between polls.
pub const INTERVAL_S: i64 = 5;
/// Added to the interval each time the CLI polls too fast (RFC 8628 §3.5).
pub const SLOW_DOWN_S: i64 = 5;
/// Wrong user codes one signed-in account may enter in 10 minutes.
pub const MAX_WRONG_CODES: i64 = 10;
/// The page where the person enters the code.
pub const VERIFICATION_PATH: &str = "/device";

const DEVICE_PREFIX: &str = "sdc_";
/// Consonants only, without look-alikes: no vowels (no words), no 0/O, 1/I/L.
const ALPHABET: &[u8; 20] = b"BCDFGHJKMNPQRSTVWXYZ";

/// The secret the CLI polls with. Stored as a hash.
pub fn new_device_code(random: &[u8; 32]) -> String {
    format!("{DEVICE_PREFIX}{}", ids::base62(random))
}

/// `XXXX-XXXX` from 8 random bytes: 20^8, about 2^34.6 codes, guessed only by
/// a signed-in account, at most [`MAX_WRONG_CODES`] times, within [`TTL_MS`].
pub fn new_user_code(random: &[u8; 8]) -> String {
    let chars: Vec<char> = random
        .iter()
        .map(|b| ALPHABET[usize::from(*b) % ALPHABET.len()] as char)
        .collect();
    format!(
        "{}-{}",
        chars[..4].iter().collect::<String>(),
        chars[4..].iter().collect::<String>()
    )
}

/// What a person typed, as stored: case, spaces and dashes do not matter.
/// `None` when it cannot be a code.
pub fn normalize_user_code(input: &str) -> Option<String> {
    let s: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if s.len() != 8 || !s.bytes().all(|b| ALPHABET.contains(&b)) {
        return None;
    }
    Some(format!("{}-{}", &s[..4], &s[4..]))
}

/// Where the person goes, with the code filled in.
pub fn verification_uri_complete(web_origin: &str, user_code: &str) -> String {
    format!(
        "{}{VERIFICATION_PATH}?code={user_code}",
        web_origin.trim_end_matches('/')
    )
}

/// The state of a device request as the token endpoint sees it.
#[derive(Debug, PartialEq, Eq)]
pub enum Poll {
    /// Not answered yet.
    Pending,
    /// Polled before the interval passed.
    SlowDown,
    Denied,
    Expired,
    /// Allowed and not yet exchanged: issue tokens for this grant.
    Allowed,
    /// Allowed and already exchanged.
    Used,
}

/// Decide a poll from the stored row. `last_poll_at` is the previous poll.
pub fn poll(
    status: &str,
    expires_at: i64,
    last_poll_at: Option<i64>,
    interval_s: i64,
    now: i64,
) -> Poll {
    if expires_at <= now {
        return Poll::Expired;
    }
    match status {
        "denied" => Poll::Denied,
        "used" => Poll::Used,
        "allowed" => Poll::Allowed,
        _ if last_poll_at.is_some_and(|t| now - t < interval_s * 1000) => Poll::SlowDown,
        _ => Poll::Pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_codes_have_the_shape_and_alphabet() {
        let c = new_user_code(&[0, 1, 2, 3, 19, 20, 255, 128]);
        assert_eq!(c.len(), 9);
        assert_eq!(&c[4..5], "-");
        assert!(
            c.bytes()
                .filter(|b| *b != b'-')
                .all(|b| ALPHABET.contains(&b))
        );
        assert_eq!(normalize_user_code(&c), Some(c));
    }

    #[test]
    fn typed_codes_are_normalized() {
        assert_eq!(normalize_user_code(" bcdf ghjk "), Some("BCDF-GHJK".into()));
        assert_eq!(normalize_user_code("bcdf-ghjk"), Some("BCDF-GHJK".into()));
        assert_eq!(normalize_user_code("BCDF-GHJ"), None);
        assert_eq!(normalize_user_code("BCDF-GHJA"), None);
        assert_eq!(normalize_user_code("BCDF-GHJ0"), None);
        assert_eq!(normalize_user_code(""), None);
    }

    #[test]
    fn device_codes_are_prefixed() {
        let d = new_device_code(&[7; 32]);
        assert!(d.starts_with("sdc_") && d.len() > 40);
    }

    #[test]
    fn polls_follow_rfc_8628() {
        let now = 1_000_000;
        assert_eq!(poll("pending", now - 1, None, 5, now), Poll::Expired);
        assert_eq!(poll("allowed", now - 1, None, 5, now), Poll::Expired);
        assert_eq!(poll("pending", now + 1, None, 5, now), Poll::Pending);
        assert_eq!(
            poll("pending", now + 1, Some(now - 4_999), 5, now),
            Poll::SlowDown
        );
        assert_eq!(
            poll("pending", now + 1, Some(now - 5_000), 5, now),
            Poll::Pending
        );
        assert_eq!(poll("allowed", now + 1, Some(now), 5, now), Poll::Allowed);
        assert_eq!(poll("denied", now + 1, None, 5, now), Poll::Denied);
        assert_eq!(poll("used", now + 1, None, 5, now), Poll::Used);
    }

    #[test]
    fn complete_uri_carries_the_code() {
        assert_eq!(
            verification_uri_complete("http://localhost:3000/", "BCDF-GHJK"),
            "http://localhost:3000/device?code=BCDF-GHJK"
        );
    }
}
