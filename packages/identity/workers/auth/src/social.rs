//! Sign-in with Google, Apple and X. The provider vouches for an email, then
//! the flow joins the magic link: a one-time token in `magic_link`, sent to the
//! web app, which calls `POST /v1/auth/verify`.
//!
//! These routes are browser navigations, so failures redirect to
//! `{WEB_ORIGIN}/signin?error=…` instead of answering JSON. Tokens, codes and
//! secrets are never logged.

use crate::signin::{find_or_create_account, safe_next, urlencode};
use crate::{AccountRow, DOMAIN, db};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_identity_core::social::{
    self, APPLE_JWKS_URL, APPLE_TOKEN_URL, AuthorizeParams, GOOGLE_JWKS_URL, GOOGLE_TOKEN_URL,
    Identity, JWKS_TTL_S, Jwk, Provider, SocialError, X_ME_URL, X_TOKEN_URL,
};
use snapfzz_identity_core::social_cookie::{clear_state_cookie, cookie_matches, set_state_cookie};
use snapfzz_identity_core::{MAGIC_LINK_TTL_MS, token_hash};
use snapfzz_shared_core::{ApiError, codes, ids};
use snapfzz_shared_edge::{self as edge, d1::P};
use worker::{Env, Method, Request, Response, Url};

/// Why a sign-in stopped. The message goes to the person; the cause is logged.
struct Failure(String);

impl From<SocialError> for Failure {
    fn from(e: SocialError) -> Self {
        Failure(e.0.to_string())
    }
}

impl From<ApiError> for Failure {
    fn from(e: ApiError) -> Self {
        edge::log(
            DOMAIN,
            "social_error",
            json!({ "code": e.code(), "status": e.status() }),
        );
        Failure("Sign-in failed. Try again.".into())
    }
}

fn secret(env: &Env, name: &str) -> Option<String> {
    edge::secret(env, name)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

fn configured(env: &Env, p: Provider) -> bool {
    p.secrets().iter().all(|n| secret(env, n).is_some())
}

fn web_origin(env: &Env) -> String {
    edge::var(env, "WEB_ORIGIN").unwrap_or_else(|| "http://127.0.0.1:3000".into())
}

fn redirect(to: &str) -> Result<Response, ApiError> {
    redirect_with_cookie(to, None)
}

/// A 302, optionally setting a cookie. Built by hand: Response::redirect has
/// immutable headers, and the edge adds its own afterwards.
fn redirect_with_cookie(to: &str, cookie: Option<&str>) -> Result<Response, ApiError> {
    let url = Url::parse(to).map_err(edge::internal("redirect url"))?;
    let h = worker::Headers::new();
    h.set("Location", url.as_str())
        .and_then(|_| h.set("Cache-Control", "no-store"))
        .and_then(|_| h.set("Referrer-Policy", "no-referrer"))
        .and_then(|_| match cookie {
            Some(c) => h.append("Set-Cookie", c),
            None => Ok(()),
        })
        .map_err(edge::internal("header"))?;
    Ok(Response::empty()
        .map_err(edge::internal("redirect"))?
        .with_status(302)
        .with_headers(h))
}

/// The key the sign-in page turns into a fixed text. Only these six exist, so
/// nothing a provider or a stranger sends is ever shown on the page.
fn error_key(message: &str) -> &'static str {
    if message.contains("cancelled") {
        "cancelled"
    } else if message.contains("took too long") {
        "expired"
    } else if message.contains("not available") {
        "unavailable"
    } else if message.contains("Too many") {
        "too_many"
    } else if message.contains("email") {
        "no_email"
    } else {
        "failed"
    }
}

/// Redirect to the sign-in page with one of its fixed error keys.
fn redirect_error(env: &Env, key: &str) -> Result<Response, ApiError> {
    redirect(&format!("{}/signin?error={key}", web_origin(env)))
}

fn to_signin_error(env: &Env, message: &str) -> Result<Response, ApiError> {
    redirect(&format!(
        "{}/signin?error={}",
        web_origin(env),
        error_key(message)
    ))
}

/// `GET /v1/auth/providers`: which buttons the sign-in page shows.
pub fn providers(env: &Env) -> Value {
    json!({ "providers": {
        "google": configured(env, Provider::Google),
        "apple": configured(env, Provider::Apple),
        "x": configured(env, Provider::X),
    } })
}

fn issuer(env: &Env) -> String {
    edge::var(env, "OAUTH_ISSUER").unwrap_or_else(|| "http://127.0.0.1:8788".into())
}

fn query(req: &Request) -> Vec<(String, String)> {
    req.url()
        .map(|u| {
            u.query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect()
        })
        .unwrap_or_default()
}

fn get<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}

/// Sign-ins one address may start per hour. Each start stores a row, and the
/// route needs no sign-in, so without a limit anyone could fill the table.
const MAX_STARTS_PER_IP_PER_HOUR: i64 = 30;

/// `GET /v1/auth/social/{provider}/start?next=/path`
pub async fn start(req: &Request, env: &Env, name: &str) -> Result<Response, ApiError> {
    let p = Provider::parse(name).ok_or_else(|| ApiError::of(&codes::ROUTE_NOT_FOUND))?;
    if !configured(env, p) {
        let msg = format!("{} sign-in is not available.", p.label());
        return to_signin_error(env, &msg);
    }
    if let Some(ip) = edge::client_ip(req)
        && edge::rate_limit(env, "social-ip", &ip, MAX_STARTS_PER_IP_PER_HOUR, 3600)
            .await
            .is_err()
    {
        return to_signin_error(env, "Too many sign-in attempts. Try again later.");
    }
    let q = query(req);
    // The web app passes the form's Turnstile token on (one use). Nothing is stored before it
    // checks out.
    if let Err(e) = crate::turnstile::check(req, env, get(&q, "turnstile")).await {
        return match e.code() {
            "identity.turnstile_failed" => redirect_error(env, "turnstile"),
            "identity.turnstile_unavailable" => redirect_error(env, "turnstile_retry"),
            _ => Err(e),
        };
    }
    let client_id = secret(env, &format!("{}_CLIENT_ID", p.as_str().to_uppercase()))
        .ok_or_else(|| ApiError::internal("client id"))?;
    let next = safe_next(get(&q, "next").map(str::to_string));
    // The web app's hash of its sign-in binding (DEC-049); the issued link carries it.
    let Some(browser_hash) = get(&q, "browser")
        .filter(|h| is_sha256_hex(h))
        .map(str::to_string)
    else {
        return to_signin_error(env, "Sign-in request is not valid.");
    };
    let now = edge::now_ms();
    let db = db(env)?;

    let state = ids::base62(&edge::random::<32>()?);
    let verifier = ids::base62(&edge::random::<48>()?);
    let nonce = ids::base62(&edge::random::<16>()?);
    edge::d1::run(
        &db,
        "DELETE FROM social_state WHERE hash IN (SELECT hash FROM social_state WHERE expires_at < ?1 LIMIT 100)",
        &[(now - 3_600_000).into()],
    )
    .await?;
    edge::d1::run(
        &db,
        "INSERT INTO social_state (hash, provider, verifier, nonce, next, created_at, expires_at, browser_hash) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        &[
            (&token_hash(&state)).into(),
            p.as_str().into(),
            (&verifier).into(),
            (&nonce).into(),
            (&next).into(),
            now.into(),
            (now + social::STATE_TTL_MS).into(),
            (&browser_hash).into(),
        ],
    )
    .await?;

    let redirect_uri = social::redirect_uri(&issuer(env), p);
    let challenge = social::pkce_challenge(&verifier);
    let url = social::authorize_url(
        p,
        &AuthorizeParams {
            client_id: &client_id,
            redirect_uri: &redirect_uri,
            state: &state,
            nonce: &nonce,
            code_challenge: &challenge,
        },
    );
    redirect_with_cookie(&url, Some(&set_state_cookie(&state)))
}

#[cfg(test)]
mod tests {
    use super::error_key;

    #[test]
    fn failures_map_to_a_fixed_set_of_keys() {
        assert_eq!(error_key("Sign-in was cancelled."), "cancelled");
        assert_eq!(error_key("Sign-in took too long. Try again."), "expired");
        assert_eq!(error_key("Google sign-in is not available."), "unavailable");
        assert_eq!(
            error_key("The email address is not verified with the provider"),
            "no_email"
        );
        assert_eq!(
            error_key("Too many sign-in attempts. Try again later."),
            "too_many"
        );
        assert_eq!(error_key("<script>alert(1)</script>"), "failed");
        assert_eq!(error_key("The provider rejected the sign-in."), "failed");
    }
}

#[derive(Deserialize)]
struct StateRow {
    provider: String,
    verifier: String,
    nonce: String,
    next: String,
    expires_at: i64,
    used_at: Option<i64>,
    browser_hash: Option<String>,
}

/// A lowercase SHA-256 hex digest, as the web app sends its binding hash.
fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// Look up the state and use it up. Only the request that flips `used_at` wins.
async fn consume_state(
    db: &worker::D1Database,
    state: &str,
    p: Provider,
    now: i64,
) -> Result<StateRow, Failure> {
    let expired = || Failure("Sign-in took too long. Try again.".into());
    let hash = token_hash(state);
    let row: Option<StateRow> = edge::d1::first(
        db,
        "SELECT provider, verifier, nonce, next, expires_at, used_at, browser_hash FROM social_state WHERE hash = ?1",
        &[(&hash).into()],
    )
    .await?;
    let row = row.ok_or_else(expired)?;
    if row.provider != p.as_str() || row.used_at.is_some() || row.expires_at <= now {
        return Err(expired());
    }
    let changed = edge::d1::run(
        db,
        "UPDATE social_state SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL",
        &[(&hash).into(), now.into()],
    )
    .await?;
    if changed != 1 {
        return Err(expired());
    }
    Ok(row)
}

/// `GET|POST /v1/auth/social/{provider}/callback`. The POST form is Apple's
/// `form_post` response mode.
pub async fn callback(req: &mut Request, env: &Env, name: &str) -> Result<Response, ApiError> {
    let Some(p) = Provider::parse(name) else {
        return Err(ApiError::of(&codes::ROUTE_NOT_FOUND));
    };
    let mut params = query(req);
    if req.method() == Method::Post {
        let body = edge::read_body(req, edge::MAX_SMALL_BODY)
            .await
            .map_err(|_| ApiError::of(&codes::INVALID_INPUT))?;
        params.extend(social::parse_form(&String::from_utf8_lossy(&body)));
    }
    let cookie = req.headers().get("Cookie").ok().flatten();
    let clear = clear_state_cookie();
    match complete(env, p, &params, cookie.as_deref()).await {
        Ok((token, next)) => {
            edge::log(
                DOMAIN,
                "social_signin",
                json!({ "provider": p.as_str(), "ok": true }),
            );
            redirect_with_cookie(
                &format!(
                    "{}/auth/callback?token={token}&next={}",
                    web_origin(env),
                    urlencode(&next)
                ),
                Some(&clear),
            )
        }
        Err(Failure(message)) => {
            edge::log(
                DOMAIN,
                "social_signin",
                json!({ "provider": p.as_str(), "ok": false, "cause": message }),
            );
            redirect_with_cookie(
                &format!("{}/signin?error={}", web_origin(env), error_key(&message)),
                Some(&clear),
            )
        }
    }
}

async fn complete(
    env: &Env,
    p: Provider,
    params: &[(String, String)],
    cookie: Option<&str>,
) -> Result<(String, String), Failure> {
    let db = db(env)?;
    let now = edge::now_ms();
    let state = get(params, "state").ok_or(Failure("Sign-in request is not valid.".into()))?;
    // Login CSRF: the answer must come back to the browser that started the sign-in.
    if !cookie_matches(cookie, state) {
        return Err(Failure("Sign-in request is not valid.".into()));
    }
    let row = consume_state(&db, state, p, now).await?;
    if get(params, "error").is_some() {
        return Err(Failure("Sign-in was cancelled.".into()));
    }
    let code = get(params, "code").ok_or(Failure("Sign-in request is not valid.".into()))?;
    let next = safe_next(Some(row.next.clone()));
    let identity = fetch_identity(env, p, code, &row, now / 1000).await?;
    let (account, new_account) = link(&db, p, &identity, now).await?;

    let token = ids::base62(&edge::random::<32>()?);
    edge::d1::run(
        &db,
        "INSERT INTO magic_link (hash, email, next, created_at, expires_at, new_account, browser_hash) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            (&token_hash(&token)).into(),
            (&account.email).into(),
            (&next).into(),
            now.into(),
            (now + MAGIC_LINK_TTL_MS).into(),
            i64::from(new_account).into(),
            row.browser_hash.as_deref().into(),
        ],
    )
    .await?;
    Ok((token, next))
}

/// The account for this provider identity: the linked one, else the one with
/// the same verified email, else a new one.
async fn link(
    db: &worker::D1Database,
    p: Provider,
    id: &Identity,
    now: i64,
) -> Result<(AccountRow, bool), Failure> {
    #[derive(Deserialize)]
    struct Linked {
        account_id: String,
    }
    let linked: Option<Linked> = edge::d1::first(
        db,
        "SELECT account_id FROM social_identity WHERE provider = ?1 AND subject = ?2",
        &[p.as_str().into(), (&id.subject).into()],
    )
    .await?;
    if let Some(l) = linked {
        let a: Option<AccountRow> = edge::d1::first(
            db,
            "SELECT id, email, name, status, created_at FROM account WHERE id = ?1",
            &[(&l.account_id).into()],
        )
        .await?;
        if let Some(a) = a {
            edge::d1::run(
                db,
                "UPDATE social_identity SET last_login_at = ?3 WHERE provider = ?1 AND subject = ?2",
                &[p.as_str().into(), (&id.subject).into(), now.into()],
            )
            .await?;
            return Ok((a, false));
        }
    }
    let (account, created) = find_or_create_account(db, &id.email, now).await?;
    edge::d1::run(
        db,
        "INSERT INTO social_identity (provider, subject, account_id, email, created_at, last_login_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?5) ON CONFLICT(provider, subject) DO UPDATE SET last_login_at = ?5",
        &[
            p.as_str().into(),
            (&id.subject).into(),
            P::S(&account.id),
            (&id.email).into(),
            now.into(),
        ],
    )
    .await?;
    Ok((account, created))
}

async fn post_form(
    url: &str,
    form: String,
    extra: Option<(&str, String)>,
) -> Result<Value, Failure> {
    let mut headers = vec![
        (
            "Content-Type",
            "application/x-www-form-urlencoded".to_string(),
        ),
        ("Accept", "application/json".to_string()),
    ];
    headers.extend(extra);
    let (status, body) = edge::https(Method::Post, url, &headers, Some(form)).await?;
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        edge::log(
            DOMAIN,
            "social_token_rejected",
            json!({ "status": status, "error": v.get("error").and_then(Value::as_str) }),
        );
        return Err(Failure("The provider rejected the sign-in.".into()));
    }
    Ok(v)
}

async fn fetch_identity(
    env: &Env,
    p: Provider,
    code: &str,
    row: &StateRow,
    now_s: i64,
) -> Result<Identity, Failure> {
    let prefix = p.as_str().to_uppercase();
    let client_id = secret(env, &format!("{prefix}_CLIENT_ID"))
        .ok_or_else(|| ApiError::internal("client id"))?;
    let redirect_uri = social::redirect_uri(&issuer(env), p);
    let verifier = p.uses_pkce().then_some(row.verifier.as_str());
    match p {
        Provider::X => {
            let client_secret = secret(env, "X_CLIENT_SECRET")
                .ok_or_else(|| ApiError::internal("client secret"))?;
            let form = social::token_form(code, &client_id, None, &redirect_uri, verifier);
            let auth = (
                "Authorization",
                social::basic_auth(&client_id, &client_secret),
            );
            let v = post_form(X_TOKEN_URL, form, Some(auth)).await?;
            let access = v
                .get("access_token")
                .and_then(Value::as_str)
                .ok_or(Failure("The provider rejected the sign-in.".into()))?;
            let (status, body) = edge::https(
                Method::Get,
                X_ME_URL,
                &[("Authorization", format!("Bearer {access}"))],
                None,
            )
            .await?;
            if !(200..300).contains(&status) {
                return Err(Failure("X did not share your account.".into()));
            }
            Ok(social::x_identity(&body)?)
        }
        Provider::Google | Provider::Apple => {
            let (token_url, jwks_url, client_secret) = if p == Provider::Google {
                let s = secret(env, "GOOGLE_CLIENT_SECRET")
                    .ok_or_else(|| ApiError::internal("client secret"))?;
                (GOOGLE_TOKEN_URL, GOOGLE_JWKS_URL, s)
            } else {
                let key = |n: &str| {
                    secret(env, n).ok_or_else(|| ApiError::internal(format!("missing {n}")))
                };
                let s = social::apple_client_secret(
                    &key("APPLE_TEAM_ID")?,
                    &key("APPLE_KEY_ID")?,
                    &client_id,
                    &key("APPLE_PRIVATE_KEY")?,
                    now_s,
                )?;
                (APPLE_TOKEN_URL, APPLE_JWKS_URL, s)
            };
            let form = social::token_form(
                code,
                &client_id,
                Some(&client_secret),
                &redirect_uri,
                verifier,
            );
            let v = post_form(token_url, form, None).await?;
            let id_token = v
                .get("id_token")
                .and_then(Value::as_str)
                .ok_or(Failure("The provider rejected the sign-in.".into()))?;
            let keys = jwks(env, p, jwks_url, id_token).await?;
            Ok(social::verify_id_token(
                p, id_token, &keys, &client_id, &row.nonce, now_s,
            )?)
        }
    }
}

/// The provider's signing keys: from KV when fresh and complete, else fetched
/// once and cached for an hour.
async fn jwks(env: &Env, p: Provider, url: &str, id_token: &str) -> Result<Vec<Jwk>, Failure> {
    let kv = env.kv("KEYS").map_err(edge::internal("kv binding KEYS"))?;
    let key = format!("jwks:{}", p.as_str());
    let jwt = social::parse_jwt(id_token)?;
    let cached = kv.get(&key).text().await.ok().flatten();
    if let Some(keys) = cached.and_then(|c| social::parse_jwks(&c).ok())
        && !social::jwk_missing(&jwt, &keys)
    {
        return Ok(keys);
    }
    let (status, body) = edge::https(Method::Get, url, &[], None).await?;
    if !(200..300).contains(&status) {
        return Err(ApiError::upstream(format!("jwks answered {status}")).into());
    }
    let keys = social::parse_jwks(&body)?;
    if let Ok(put) = kv.put(&key, body) {
        let _ = put.expiration_ttl(JWKS_TTL_S).execute().await;
    }
    Ok(keys)
}
