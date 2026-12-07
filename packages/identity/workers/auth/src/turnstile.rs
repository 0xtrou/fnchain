//! Cloudflare Turnstile on the routes that start a sign-in or create an account without a
//! session. The check itself is in `snapfzz_identity_core::turnstile`.
//!
//! The secret is `TURNSTILE_SECRET_KEY`. Without it the route refuses (fail closed).
//! `TURNSTILE_HOSTNAMES` lists the sites the widget runs on (default: the host of
//! `WEB_ORIGIN`); `TURNSTILE_ACTION` overrides the expected action (empty turns the check off).

use snapfzz_identity_core::turnstile::{self, Config, TIMEOUT_MS, Transport};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_edge as edge;
use worker::{Env, Method, Request};

struct Cloudflare;

impl Transport for Cloudflare {
    async fn post_form(&self, url: &str, body: String) -> Result<(u16, String), ApiError> {
        edge::https_timeout(
            Method::Post,
            url,
            &[(
                "Content-Type",
                "application/x-www-form-urlencoded".to_string(),
            )],
            Some(body),
            TIMEOUT_MS,
        )
        .await
    }
}

/// Refuse the request unless `token` is a fresh, valid Turnstile token for this site.
pub async fn check(req: &Request, env: &Env, token: Option<&str>) -> Result<(), ApiError> {
    let secret = edge::secret(env, "TURNSTILE_SECRET_KEY")?;
    let web = edge::var(env, "WEB_ORIGIN").unwrap_or_else(|| "http://127.0.0.1:3000".into());
    let hostnames = turnstile::hostnames(edge::var(env, "TURNSTILE_HOSTNAMES").as_deref(), &web);
    let action = edge::var(env, "TURNSTILE_ACTION");
    let cfg = Config {
        secret: &secret,
        hostnames: &hostnames,
        action: turnstile::action(action.as_deref()),
    };
    let ip = edge::client_ip(req);
    let result = turnstile::verify(&Cloudflare, &cfg, token, ip.as_deref()).await;
    if let Err(e) = &result {
        edge::log(
            crate::DOMAIN,
            "turnstile_refused",
            serde_json::json!({ "code": e.code() }),
        );
    }
    result
}
