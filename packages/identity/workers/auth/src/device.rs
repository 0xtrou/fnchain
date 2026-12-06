//! Device sign-in (RFC 8628, ADR-038) for the Snapfzz CLI: the CLI asks for a
//! code pair, the person enters the short code on the website while signed in,
//! and the CLI polls `/oauth/token` until it is allowed or denied.

use crate::oauth::{Checked, check_limit, cli_client, upsert_grant, web_origin};
use crate::token::{form, grant_err, grant_state, issue, need};
use crate::{db, session_account};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_identity_core::device::{self as d, Poll};
use snapfzz_identity_core::errors::{
    DEVICE_CODE_INVALID, OAUTH_ACCESS_DENIED, OAUTH_AUTHORIZATION_PENDING, OAUTH_EXPIRED_TOKEN,
    OAUTH_INVALID_CLIENT, OAUTH_INVALID_SCOPE, OAUTH_SLOW_DOWN,
};
use snapfzz_identity_core::oauth as o;
use snapfzz_identity_core::token_hash;
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_edge as edge;
use std::collections::HashMap;
use worker::{Env, Request};

/// The device flow is for the first-party CLI only: a third-party app gets the
/// redirect flow, where the consent page shows where the answer goes.
fn cli_only(client_id: &str) -> Result<(), ApiError> {
    if client_id == o::CLI_CLIENT_ID {
        Ok(())
    } else {
        Err(ApiError::new(
            &OAUTH_INVALID_CLIENT,
            "Device sign-in is only for the Snapfzz CLI.",
        ))
    }
}

/// `POST /oauth/device_authorization` (form: `client_id`, `scope`).
pub async fn start(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let f = form(req).await?;
    cli_only(need(&f, "client_id")?)?;
    let scopes = o::parse_scopes(f.get("scope").map_or("", String::as_str))?;
    if scopes.is_empty() {
        return Err(
            ApiError::new(&OAUTH_INVALID_SCOPE, "Ask for at least one scope.").with_field("scope"),
        );
    }
    let device_code = d::new_device_code(&edge::random::<32>()?);
    let now = edge::now_ms();
    // A clash of user codes is rare (20^8); the unique index refuses it and the CLI asks again.
    let user_code = d::new_user_code(&edge::random::<8>()?);
    edge::d1::run(
        &db(env)?,
        "INSERT INTO device_auth (device_hash, user_code, client_id, scopes, interval_s, created_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            (&token_hash(&device_code)).into(),
            (&user_code).into(),
            o::CLI_CLIENT_ID.into(),
            (&scopes.join(" ")).into(),
            d::INTERVAL_S.into(),
            now.into(),
            (now + d::TTL_MS).into(),
        ],
    )
    .await?;
    let web = web_origin(env);
    Ok(json!({
        "device_code": device_code,
        "user_code": user_code,
        "verification_uri": format!("{}{}", web.trim_end_matches('/'), d::VERIFICATION_PATH),
        "verification_uri_complete": d::verification_uri_complete(&web, &user_code),
        "expires_in": d::TTL_MS / 1000,
        "interval": d::INTERVAL_S,
    }))
}

#[derive(Deserialize)]
struct Pending {
    device_hash: String,
    scopes: String,
    created_at: i64,
}

/// The pending request behind a typed code. A wrong code counts against the
/// signed-in account, so codes cannot be guessed from one account.
async fn pending(env: &Env, account_id: &str, typed: &str) -> Result<(String, Pending), ApiError> {
    let invalid = || ApiError::of(&DEVICE_CODE_INVALID).with_field("code");
    let found = match d::normalize_user_code(typed) {
        Some(code) => edge::d1::first::<Pending>(
            &db(env)?,
            "SELECT device_hash, scopes, created_at FROM device_auth \
             WHERE user_code = ?1 AND status = 'pending' AND expires_at > ?2",
            &[(&code).into(), edge::now_ms().into()],
        )
        .await?
        .map(|p| (code, p)),
        None => None,
    };
    match found {
        Some(f) => Ok(f),
        None => {
            if let Err(retry) =
                edge::rate_limit(env, "device-code", account_id, d::MAX_WRONG_CODES, 600).await
            {
                return Err(ApiError::of(&codes::RATE_LIMITED).with("retry_after_s", retry));
            }
            Err(invalid())
        }
    }
}

fn scope_info(scopes: &str) -> Vec<&'static o::ScopeInfo> {
    let ids: Vec<&str> = scopes.split_whitespace().collect();
    o::SCOPES.iter().filter(|s| ids.contains(&s.id)).collect()
}

/// `GET /v1/oauth/device?code=`: what the website shows before the person decides.
pub async fn info(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let a = session_account(req, env).await?;
    let url = req.url().map_err(edge::internal("url"))?;
    let typed = url
        .query_pairs()
        .find(|(k, _)| k == "code")
        .map(|(_, v)| v.to_string())
        .unwrap_or_default();
    let (code, p) = pending(env, &a.id, &typed).await?;
    let c = cli_client();
    Ok(json!({
        "user_code": code, "client_id": c.id, "client_name": c.name, "verified": true,
        "scopes": scope_info(&p.scopes), "requested_at": p.created_at,
    }))
}

#[derive(Deserialize)]
struct Decision {
    code: String,
    decision: String,
    #[serde(default)]
    daily_limit_usd_cents: Option<i64>,
}

/// `POST /v1/oauth/device`: allow or deny a code, signed in on the website.
pub async fn decide(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let a = session_account(req, env).await?;
    let body: Decision = edge::read_small_json(req).await?;
    let (code, p) = pending(env, &a.id, &body.code).await?;
    let db = db(env)?;
    match body.decision.as_str() {
        "deny" => {
            edge::d1::run(
                &db,
                "UPDATE device_auth SET status = 'denied', account_id = ?2 WHERE device_hash = ?1 AND status = 'pending'",
                &[(&p.device_hash).into(), (&a.id).into()],
            )
            .await?;
            Ok(json!({ "user_code": code, "status": "denied" }))
        }
        "allow" => {
            let limit = check_limit(body.daily_limit_usd_cents)?;
            let checked = Checked {
                client: cli_client(),
                scopes: o::parse_scopes(&p.scopes)?,
            };
            let grant_id = upsert_grant(env, &a.id, &checked, limit).await?;
            let changed = edge::d1::run(
                &db,
                "UPDATE device_auth SET status = 'allowed', account_id = ?2, grant_id = ?3 \
                 WHERE device_hash = ?1 AND status = 'pending'",
                &[(&p.device_hash).into(), (&a.id).into(), (&grant_id).into()],
            )
            .await?;
            if changed != 1 {
                return Err(ApiError::of(&DEVICE_CODE_INVALID).with_field("code"));
            }
            Ok(json!({ "user_code": code, "status": "allowed" }))
        }
        _ => Err(ApiError::invalid(
            "decision",
            "Decision must be allow or deny.",
        )),
    }
}

#[derive(Deserialize)]
struct Row {
    client_id: String,
    scopes: String,
    status: String,
    grant_id: Option<String>,
    interval_s: i64,
    last_poll_at: Option<i64>,
    expires_at: i64,
}

/// `POST /oauth/token` with the device code grant type.
pub async fn exchange(env: &Env, f: &HashMap<String, String>) -> Result<Value, ApiError> {
    let client_id = need(f, "client_id")?;
    cli_only(client_id)?;
    let hash = token_hash(need(f, "device_code")?);
    let db = db(env)?;
    let row: Option<Row> = edge::d1::first(
        &db,
        "SELECT client_id, scopes, status, grant_id, interval_s, last_poll_at, expires_at \
         FROM device_auth WHERE device_hash = ?1",
        &[(&hash).into()],
    )
    .await?;
    let row = row.ok_or_else(|| grant_err("The device code is not valid."))?;
    if row.client_id != client_id {
        return Err(grant_err("The device code was issued to another app."));
    }
    let now = edge::now_ms();
    match d::poll(
        &row.status,
        row.expires_at,
        row.last_poll_at,
        row.interval_s,
        now,
    ) {
        Poll::Expired | Poll::Used => Err(ApiError::of(&OAUTH_EXPIRED_TOKEN)),
        Poll::Denied => Err(ApiError::of(&OAUTH_ACCESS_DENIED)),
        Poll::SlowDown => {
            edge::d1::run(
                &db,
                "UPDATE device_auth SET interval_s = interval_s + ?2, last_poll_at = ?3 WHERE device_hash = ?1",
                &[(&hash).into(), d::SLOW_DOWN_S.into(), now.into()],
            )
            .await?;
            Err(ApiError::of(&OAUTH_SLOW_DOWN))
        }
        Poll::Pending => {
            edge::d1::run(
                &db,
                "UPDATE device_auth SET last_poll_at = ?2 WHERE device_hash = ?1",
                &[(&hash).into(), now.into()],
            )
            .await?;
            Err(ApiError::of(&OAUTH_AUTHORIZATION_PENDING))
        }
        Poll::Allowed => {
            // Single use: only the poll that flips the status gets the tokens.
            let changed = edge::d1::run(
                &db,
                "UPDATE device_auth SET status = 'used', last_poll_at = ?2 WHERE device_hash = ?1 AND status = 'allowed'",
                &[(&hash).into(), now.into()],
            )
            .await?;
            let grant_id = row
                .grant_id
                .filter(|_| changed == 1)
                .ok_or_else(|| ApiError::of(&OAUTH_EXPIRED_TOKEN))?;
            let g = grant_state(env, &grant_id).await?;
            issue(
                env,
                &grant_id,
                &o::intersect_scopes(&row.scopes, &g.scopes).join(" "),
            )
            .await
        }
    }
}
