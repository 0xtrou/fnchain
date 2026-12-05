//! Binds a social sign-in to the browser that started it (login CSRF).
//!
//! `start` sets the `state` in a cookie on the auth host; the callback accepts
//! the provider's answer only when the cookie in the same browser holds the same
//! state. A callback URL prepared by someone else carries their state, which
//! the victim's browser has no cookie for, so it is refused.
//!
//! Apple answers with a cross-site `form_post`, so the cookie is `SameSite=None`
//! (with `Secure`, which the browser requires for it). It is `HttpOnly`, scoped
//! to the social paths, and lives no longer than the state row.

use crate::social::STATE_TTL_MS;

pub const STATE_COOKIE: &str = "snapfzz_social_state";
const PATH: &str = "/v1/auth/social/";

/// `Set-Cookie` value that stores `state` for the callback.
pub fn set_state_cookie(state: &str) -> String {
    format!(
        "{STATE_COOKIE}={state}; Max-Age={}; Path={PATH}; HttpOnly; Secure; SameSite=None",
        STATE_TTL_MS / 1000
    )
}

/// `Set-Cookie` value that removes the cookie once the callback has used it.
pub fn clear_state_cookie() -> String {
    format!("{STATE_COOKIE}=; Max-Age=0; Path={PATH}; HttpOnly; Secure; SameSite=None")
}

/// The state cookie's value in a `Cookie` request header, if any.
pub fn state_from_cookie_header(header: Option<&str>) -> Option<&str> {
    header?
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find(|(name, _)| *name == STATE_COOKIE)
        .map(|(_, value)| value)
        .filter(|v| !v.is_empty())
}

/// Whether the browser's cookie holds exactly this state, compared in constant time.
pub fn cookie_matches(header: Option<&str>, state: &str) -> bool {
    let Some(cookie) = state_from_cookie_header(header) else {
        return false;
    };
    let (a, b) = (cookie.as_bytes(), state.as_bytes());
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_browser_passes() {
        let header = format!("theme=dark; {STATE_COOKIE}=abc123; other=1");
        assert!(cookie_matches(Some(&header), "abc123"));
    }

    #[test]
    fn a_prepared_callback_from_someone_else_is_refused() {
        // The victim has no cookie, or a cookie from their own earlier attempt.
        assert!(!cookie_matches(None, "attacker_state"));
        assert!(!cookie_matches(Some("theme=dark"), "attacker_state"));
        let own = format!("{STATE_COOKIE}=victim_state");
        assert!(!cookie_matches(Some(&own), "attacker_state"));
        assert!(!cookie_matches(Some(&own), "victim_stat"));
        assert!(!cookie_matches(Some(&format!("{STATE_COOKIE}=")), ""));
    }

    #[test]
    fn another_cookie_with_a_similar_name_does_not_count() {
        let header = format!("x{STATE_COOKIE}=abc; {STATE_COOKIE}_old=abc");
        assert!(!cookie_matches(Some(&header), "abc"));
    }

    #[test]
    fn cookies_are_scoped_and_cross_site_capable() {
        let set = set_state_cookie("s1");
        assert!(set.starts_with(&format!("{STATE_COOKIE}=s1;")));
        for attr in [
            "HttpOnly",
            "Secure",
            "SameSite=None",
            "Path=/v1/auth/social/",
            "Max-Age=600",
        ] {
            assert!(set.contains(attr), "{attr}");
        }
        assert!(clear_state_cookie().contains("Max-Age=0"));
    }
}
