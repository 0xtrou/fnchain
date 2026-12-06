//! Who is asking: a website session, or the Snapfzz CLI with a `console` token
//! (ADR-036). Reads accept both. Sensitive changes from the CLI need an
//! approval the person gave on the website; approving, connecting apps and
//! adding passkeys stay website-only.

use crate::{AccountRow, db, session_account};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_identity_core::approvals::{self as ap, Change};
use snapfzz_identity_core::errors::{APPROVAL_INVALID, APPROVAL_REQUIRED, INVALID_TOKEN};
use snapfzz_identity_core::key_hash;
use snapfzz_shared_core::{ApiError, codes, time};
use snapfzz_shared_edge as edge;
use worker::{Env, Request};

/// OAuth access tokens start with this.
pub const ACCESS_PREFIX: &str = "snapfzzo_";

pub enum Via {
    Session,
    Cli {
        grant_id: String,
        scopes: Vec<String>,
        expires_at: i64,
    },
}

pub struct Principal {
    pub account: AccountRow,
    pub via: Via,
}

impl Principal {
    /// The `auth` block of `/v1/me` and `/internal/principal`.
    pub fn auth_json(&self) -> Value {
        match &self.via {
            Via::Session => json!({ "via": "session" }),
            Via::Cli {
                grant_id,
                scopes,
                expires_at,
            } => json!({
                "via": "cli", "connection_id": grant_id, "scopes": scopes,
                "expires_at": time::rfc3339(*expires_at),
            }),
        }
    }
}

#[derive(Deserialize)]
struct TokenRow {
    access_expires_at: i64,
    revoked_at: Option<i64>,
    scopes: String,
    grant_id: String,
    client_id: String,
    grant_scopes: String,
    grant_revoked_at: Option<i64>,
    id: String,
    email: String,
    name: Option<String>,
    status: String,
    created_at: i64,
}

async fn cli_token(env: &Env, token: &str) -> Result<Principal, ApiError> {
    let hash = key_hash(&edge::secret(env, "KEY_PEPPER")?, token);
    let row: Option<TokenRow> = edge::d1::first(
        &db(env)?,
        "SELECT t.access_expires_at, t.revoked_at, t.scopes, g.id AS grant_id, g.client_id, g.scopes AS grant_scopes, \
         g.revoked_at AS grant_revoked_at, a.id, a.email, a.name, a.status, a.created_at \
         FROM oauth_token t JOIN agent_grant g ON g.id = t.grant_id JOIN account a ON a.id = g.account_id \
         WHERE t.access_hash = ?1",
        &[(&hash).into()],
    )
    .await?;
    let r = row.ok_or_else(|| ApiError::of(&INVALID_TOKEN))?;
    if r.revoked_at.is_some() || r.grant_revoked_at.is_some() {
        return Err(ApiError::new(
            &INVALID_TOKEN,
            "This CLI connection was disconnected. Sign in again.",
        ));
    }
    if r.access_expires_at <= edge::now_ms() {
        return Err(ApiError::new(
            &INVALID_TOKEN,
            "Access token expired. Refresh it.",
        ));
    }
    let scopes = snapfzz_identity_core::oauth::intersect_scopes(&r.scopes, &r.grant_scopes);
    if r.client_id != snapfzz_identity_core::oauth::CLI_CLIENT_ID
        || !scopes.iter().any(|s| s == "console")
    {
        return Err(ApiError::new(
            &codes::FORBIDDEN,
            "This token cannot manage the account. Sign in with the Snapfzz CLI, or use the website.",
        ));
    }
    if r.status != "active" {
        return Err(ApiError::new(
            &codes::FORBIDDEN,
            "This account is suspended.",
        ));
    }
    Ok(Principal {
        account: AccountRow {
            id: r.id,
            email: r.email,
            name: r.name,
            status: r.status,
            created_at: r.created_at,
        },
        via: Via::Cli {
            grant_id: r.grant_id,
            scopes,
            expires_at: r.access_expires_at,
        },
    })
}

/// The account behind a website session or a CLI `console` token.
pub async fn principal(req: &Request, env: &Env) -> Result<Principal, ApiError> {
    match edge::bearer(req) {
        Some(t) if t.starts_with(ACCESS_PREFIX) => {
            let p = cli_token(env, &t).await?;
            // A ban also stops CLI tokens issued before it (ADR-033).
            snapfzz_security_edge::refuse_account(env, &p.account.id).await?;
            Ok(p)
        }
        _ => Ok(Principal {
            account: session_account(req, env).await?,
            via: Via::Session,
        }),
    }
}

/// Use an approval for exactly this change: approved, not expired, filed by
/// this CLI connection, never used. Atomic, so it works once.
pub async fn consume(
    env: &Env,
    account_id: &str,
    grant_id: &str,
    approval_id: &str,
    change: &Change,
) -> Result<(), ApiError> {
    let now = edge::now_ms();
    let n = edge::d1::run(
        &db(env)?,
        "UPDATE approval SET status = 'used', used_at = ?6 \
         WHERE id = ?1 AND account_id = ?2 AND grant_id = ?3 AND action = ?4 AND payload_hash = ?5 \
         AND status = 'approved' AND expires_at > ?6",
        &[
            approval_id.into(),
            account_id.into(),
            grant_id.into(),
            change.action.into(),
            (&change.hash()).into(),
            now.into(),
        ],
    )
    .await?;
    if n == 1 {
        Ok(())
    } else {
        Err(ApiError::of(&APPROVAL_INVALID).with_field(ap::HEADER))
    }
}

/// The account that may make this change. A website session may; the CLI
/// must send the id of an approval for exactly this change.
pub async fn authorize_change(
    req: &Request,
    env: &Env,
    change: &Change,
) -> Result<AccountRow, ApiError> {
    let p = principal(req, env).await?;
    let Via::Cli { grant_id, .. } = &p.via else {
        return Ok(p.account);
    };
    let id = req
        .headers()
        .get(ap::HEADER)
        .ok()
        .flatten()
        .unwrap_or_default();
    if id.trim().is_empty() {
        return Err(ApiError::new(
            &APPROVAL_REQUIRED,
            format!(
                "{} needs your approval. Request it with POST /v1/approvals.",
                change.action
            ),
        ));
    }
    consume(env, &p.account.id, grant_id, id.trim(), change).await?;
    Ok(p.account)
}
