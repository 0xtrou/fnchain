//! Magic-link sign-in and sessions. A new email creates its account on first
//! sign-in.

use crate::{AccountRow, db, email};
use fnchain_identity_core::errors::{
    EMAIL_RATE_LIMITED, MAGIC_LINK_INVALID, MAGIC_LINK_OTHER_BROWSER, MAX_LINKS_PER_HOUR,
};
use fnchain_identity_core::free_grants::canonical_email;
use fnchain_identity_core::{
    MAGIC_LINK_TTL_MS, SESSION_TTL_MS, Session, normalize_email, sign_session, token_hash,
};
use fnchain_shared_core::{ApiError, codes, ids, time};
use fnchain_shared_edge::{self as edge, d1::P};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{Env, Request};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkInput {
    email: String,
    #[serde(default)]
    next: Option<String>,
    /// A random value the web app keeps in an HttpOnly cookie of the browser that asks for
    /// the link (DEC-049). Only its hash is stored; the link works only where it is presented.
    browser: String,
    /// The Turnstile token of the sign-in form (`cf-turnstile-response`). Checked with
    /// Cloudflare before anything is stored or sent.
    #[serde(default)]
    turnstile: Option<String>,
}

/// A browser binding must be a long random value, not something a person could guess.
fn browser_ok(b: &str) -> bool {
    (32..=128).contains(&b.len())
        && b.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

/// Only same-site paths are allowed after sign-in (rules in the core).
pub(crate) fn safe_next(next: Option<String>) -> String {
    fnchain_identity_core::safe_next(next.as_deref())
}

/// Magic links one address may ask for per hour, whatever email it types.
const MAX_LINK_REQUESTS_PER_IP_PER_HOUR: i64 = 10;

pub async fn magic_link(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: LinkInput = edge::read_small_json(req).await?;
    let email = normalize_email(&input.email)?;
    // A banned email or domain gets no link (ADR-033).
    fnchain_security_edge::refuse_email(env, &email).await?;
    let next = safe_next(input.next);
    if !browser_ok(&input.browser) {
        return Err(ApiError::invalid(
            "browser",
            "Sign in from the Fnchain website.",
        ));
    }
    // Local runs share one address, so the per-address limit is off in dev mode.
    // The per-email limit below still applies.
    let dev = edge::dev_mode(env)?;
    if !dev
        && let Some(ip) = edge::client_ip(req)
        && let Err(retry) = edge::rate_limit(
            env,
            "magic-ip",
            &ip,
            MAX_LINK_REQUESTS_PER_IP_PER_HOUR,
            3600,
        )
        .await
    {
        return Err(ApiError::of(&EMAIL_RATE_LIMITED).with("retry_after_s", retry));
    }
    // After the cheap checks and the per-address limit, before anything is stored or mailed.
    crate::turnstile::check(req, env, input.turnstile.as_deref()).await?;
    let db = db(env)?;
    let now = edge::now_ms();

    #[derive(Deserialize)]
    struct Count {
        n: i64,
    }
    let recent: Option<Count> = edge::d1::first(
        &db,
        "SELECT COUNT(*) AS n FROM magic_link WHERE email = ?1 AND created_at > ?2",
        &[(&email).into(), (now - 3_600_000).into()],
    )
    .await?;
    if recent.map_or(0, |c| c.n) >= MAX_LINKS_PER_HOUR {
        return Err(ApiError::of(&EMAIL_RATE_LIMITED).with("retry_after_s", 600));
    }

    let token = ids::base62(&edge::random::<32>()?);
    edge::d1::run(
        &db,
        "INSERT INTO magic_link (hash, email, next, created_at, expires_at, browser_hash) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        &[
            (&token_hash(&token)).into(),
            (&email).into(),
            (&next).into(),
            now.into(),
            (now + MAGIC_LINK_TTL_MS).into(),
            (&token_hash(&input.browser)).into(),
        ],
    )
    .await?;

    let web = edge::var(env, "WEB_ORIGIN").unwrap_or_else(|| "http://127.0.0.1:3000".into());
    let link = format!(
        "{web}/auth/callback?token={token}&next={}",
        urlencode(&next)
    );
    // The link is returned in the response only in dev mode (`ENVIRONMENT=dev`
    // and `DEV_MODE=1`). Anything else, including an unknown environment, mails it.
    if dev {
        return Ok(json!({ "sent": true, "dev_link": link }));
    }
    email::send_sign_in(env, &email, &link).await?;
    Ok(json!({ "sent": true }))
}

pub(crate) fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifyInput {
    token: String,
    /// The binding cookie of the browser that opened the link, if it has one.
    #[serde(default)]
    browser: Option<String>,
}

#[derive(Deserialize)]
struct LinkRow {
    email: String,
    new_account: i64,
    expires_at: i64,
    used_at: Option<i64>,
    browser_hash: Option<String>,
}

/// The account for a verified email, created on first sign-in. The flag says
/// whether this call created it.
pub(crate) async fn find_or_create_account(
    db: &worker::D1Database,
    email: &str,
    now: i64,
) -> Result<(AccountRow, bool), ApiError> {
    const SELECT: &str = "SELECT id, email, name, status, created_at FROM account WHERE email = ?1";
    let existing: Option<AccountRow> = edge::d1::first(db, SELECT, &[email.into()]).await?;
    if let Some(a) = existing {
        return Ok((a, false));
    }
    let id = ids::id("acc", &edge::random::<12>()?);
    edge::d1::run(
        db,
        "INSERT INTO account (id, email, created_at, email_canonical) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(email) DO NOTHING",
        &[
            (&id).into(),
            email.into(),
            now.into(),
            (&canonical_email(email)).into(),
        ],
    )
    .await?;
    let a: Option<AccountRow> = edge::d1::first(db, SELECT, &[email.into()]).await?;
    let a = a.ok_or_else(|| ApiError::internal("account insert lost"))?;
    let created = a.id == id;
    Ok((a, created))
}

/// Whether the browser opening a link is the one that asked for it. A link without a
/// binding, issued before DEC-049, is refused like one opened elsewhere.
fn same_browser(stored: Option<&str>, presented: Option<&str>) -> bool {
    match (stored, presented) {
        (Some(h), Some(b)) if browser_ok(b) => {
            let want = token_hash(b);
            h.len() == want.len()
                && h.bytes()
                    .zip(want.bytes())
                    .fold(0u8, |acc, (x, y)| acc | (x ^ y))
                    == 0
        }
        _ => false,
    }
}

pub async fn verify(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: VerifyInput = edge::read_small_json(req).await?;
    let db = db(env)?;
    let now = edge::now_ms();
    let hash = token_hash(input.token.trim());
    let link: Option<LinkRow> = edge::d1::first(
        &db,
        "SELECT email, new_account, expires_at, used_at, browser_hash FROM magic_link WHERE hash = ?1",
        &[(&hash).into()],
    )
    .await?;
    let link = link.ok_or_else(|| ApiError::of(&MAGIC_LINK_INVALID))?;
    if link.used_at.is_some() || link.expires_at <= now {
        return Err(ApiError::of(&MAGIC_LINK_INVALID));
    }
    // Checked before the link is used up, so a mail scanner or another browser opening it
    // does not spend it (DEC-049).
    if !same_browser(link.browser_hash.as_deref(), input.browser.as_deref()) {
        return Err(ApiError::of(&MAGIC_LINK_OTHER_BROWSER));
    }
    // Single use: only the request that flips used_at wins.
    let changed = edge::d1::run(
        &db,
        "UPDATE magic_link SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL",
        &[(&hash).into(), now.into()],
    )
    .await?;
    if changed != 1 {
        return Err(ApiError::of(&MAGIC_LINK_INVALID));
    }

    let (account, created) = find_or_create_account(&db, &link.email, now).await?;
    let new_account = created || link.new_account == 1;
    issue_session(env, &db, &account, new_account, now).await
}

/// Check the account is active and not banned, create its session row and sign the token.
/// Shared by every sign-in method.
pub async fn issue_session(
    env: &Env,
    db: &worker::D1Database,
    account: &AccountRow,
    new_account: bool,
    now: i64,
) -> Result<Value, ApiError> {
    if account.status != "active" {
        return Err(ApiError::new(
            &codes::FORBIDDEN,
            "This account is suspended.",
        ));
    }
    // Banned accounts, emails and email domains are refused by every sign-in method (ADR-033).
    fnchain_security_edge::refuse_account(env, &account.id).await?;
    fnchain_security_edge::refuse_email(env, &account.email).await?;
    crate::free_grants::remember(db, account).await?;
    let sid = ids::id("ses", &edge::random::<16>()?);
    let exp = now + SESSION_TTL_MS;
    edge::d1::run(
        db,
        "INSERT INTO session (id, account_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
        &[(&sid).into(), P::S(&account.id), now.into(), exp.into()],
    )
    .await?;
    let secret = edge::secret(env, "SESSION_SECRET")?;
    let token = sign_session(
        &secret,
        &Session {
            sid,
            account_id: account.id.clone(),
            exp,
        },
    );
    Ok(json!({
        "session_token": token, "expires_at": time::rfc3339(exp),
        "account": account.to_json(), "new_account": new_account,
    }))
}

pub async fn logout(req: &Request, env: &Env) -> Result<(), ApiError> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    let secret = edge::secret(env, "SESSION_SECRET")?;
    let s = fnchain_identity_core::verify_session(&secret, &token, edge::now_ms())?;
    let db = db(env)?;
    edge::d1::run(
        &db,
        "UPDATE session SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
        &[(&s.sid).into(), edge::now_ms().into()],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_paths() {
        assert_eq!(safe_next(None), "/app");
        assert_eq!(safe_next(Some("/app/keys".into())), "/app/keys");
        assert_eq!(safe_next(Some("//evil.com".into())), "/app");
        assert_eq!(safe_next(Some("https://evil.com".into())), "/app");
        assert_eq!(urlencode("/app?x=1"), "/app%3Fx%3D1");
    }

    #[test]
    fn a_link_works_only_in_the_browser_that_asked_for_it() {
        let mine = "b".repeat(43);
        let other = "c".repeat(43);
        let stored = token_hash(&mine);
        assert!(same_browser(Some(&stored), Some(&mine)));
        assert!(!same_browser(Some(&stored), Some(&other)));
        assert!(!same_browser(Some(&stored), None));
        assert!(!same_browser(None, Some(&mine)));
        assert!(!browser_ok("short"));
        assert!(!browser_ok(&format!("{}!", "a".repeat(40))));
    }
}
