//! Passkeys (WebAuthn): sign-in with a discoverable credential, and adding,
//! listing and removing passkeys for a signed-in account. The checks live in
//! `snapfzz_identity_core::passkey`; this file stores challenges and credentials.

use crate::principal::{authorize_change, principal};
use crate::{AccountRow, db, session_account, signin};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_identity_core::approvals::change;
use snapfzz_identity_core::errors::{
    MAX_PASSKEYS, PASSKEY_ALREADY_REGISTERED, PASSKEY_INVALID, PASSKEY_NOT_FOUND,
    PASSKEY_REGISTRATION_INVALID, TOO_MANY_PASSKEYS,
};
use snapfzz_identity_core::passkey::{
    self, CHALLENGE_TTL_MS, Reason, Rp, TIMEOUT_MS, b64, parse_client_data, rp_id_from_origin,
    unb64,
};
use snapfzz_shared_core::{ApiError, ids, time};
use snapfzz_shared_edge::{self as edge, d1::P};
use worker::{D1Database, Env, Request};

const MAX_CLIENT_DATA: usize = 4096;
const MAX_AUTH_DATA: usize = 4096;
const MAX_ATTESTATION: usize = 16 * 1024;
const MAX_NAME_CHARS: usize = 60;

/// `(origin, rp_id)` from `WEB_ORIGIN`.
fn relying_party(env: &Env) -> Result<(String, String), ApiError> {
    let origin = edge::var(env, "WEB_ORIGIN").unwrap_or_else(|| "http://127.0.0.1:3000".into());
    let origin = origin.trim_end_matches('/').to_string();
    let id = rp_id_from_origin(&origin)
        .ok_or_else(|| ApiError::internal("WEB_ORIGIN is not an origin"))?;
    Ok((origin, id))
}

/// Store a new single-use challenge and return it (base64url).
async fn new_challenge(
    db: &D1Database,
    purpose: &str,
    account_id: Option<&str>,
    now: i64,
) -> Result<String, ApiError> {
    edge::d1::run(
        db,
        "DELETE FROM passkey_challenge WHERE challenge IN (SELECT challenge FROM passkey_challenge WHERE expires_at < ?1 LIMIT 100)",
        &[(now - 3_600_000).into()],
    )
    .await?;
    let challenge = b64(&edge::random::<32>()?);
    edge::d1::run(
        db,
        "INSERT INTO passkey_challenge (challenge, purpose, account_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        &[
            (&challenge).into(),
            purpose.into(),
            account_id.into(),
            now.into(),
            (now + CHALLENGE_TTL_MS).into(),
        ],
    )
    .await?;
    Ok(challenge)
}

/// Mark a challenge used. True only for the request that wins, and only for
/// an unexpired challenge of this purpose (and account, for `register`).
async fn consume_challenge(
    db: &D1Database,
    challenge: &str,
    purpose: &str,
    account_id: Option<&str>,
    now: i64,
) -> Result<bool, ApiError> {
    let n = edge::d1::run(
        db,
        "UPDATE passkey_challenge SET used_at = ?2 WHERE challenge = ?1 AND purpose = ?3 \
         AND used_at IS NULL AND expires_at > ?2 AND account_id IS ?4",
        &[
            challenge.into(),
            now.into(),
            purpose.into(),
            account_id.into(),
        ],
    )
    .await?;
    Ok(n == 1)
}

fn decode(s: &str, field: &str, max: usize) -> Result<Vec<u8>, ApiError> {
    let bad = || ApiError::invalid(field, "Send base64url without padding.");
    if s.len() > max * 2 {
        return Err(bad());
    }
    let b = unb64(s).ok_or_else(bad)?;
    if b.len() > max {
        return Err(bad());
    }
    Ok(b)
}

fn rejected(why: &str) -> ApiError {
    edge::log(crate::DOMAIN, "passkey_rejected", json!({ "reason": why }));
    ApiError::of(&PASSKEY_INVALID)
}

/// Sign-in challenges one address may ask for per hour. Each one is a stored
/// row, so an open endpoint would let anyone fill the table.
const MAX_AUTH_OPTIONS_PER_IP_PER_HOUR: i64 = 120;

pub async fn auth_options(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    if let Some(ip) = edge::client_ip(req)
        && let Err(retry) = edge::rate_limit(
            env,
            "passkey-ip",
            &ip,
            MAX_AUTH_OPTIONS_PER_IP_PER_HOUR,
            3600,
        )
        .await
    {
        return Err(
            ApiError::of(&snapfzz_shared_core::codes::RATE_LIMITED).with("retry_after_s", retry)
        );
    }
    let _: Value = edge::read_small_json(req).await?;
    let (_, rp_id) = relying_party(env)?;
    let challenge = new_challenge(&db(env)?, "auth", None, edge::now_ms()).await?;
    Ok(json!({
        "challenge": challenge, "rp_id": rp_id,
        "timeout_ms": TIMEOUT_MS, "user_verification": "required",
    }))
}

#[derive(Deserialize)]
struct AssertionResponse {
    client_data_json: String,
    authenticator_data: String,
    signature: String,
    #[serde(default)]
    user_handle: Option<String>,
}

#[derive(Deserialize)]
struct AssertionInput {
    id: String,
    raw_id: String,
    #[serde(rename = "type")]
    kind: String,
    response: AssertionResponse,
}

#[derive(Deserialize)]
struct LoginRow {
    pid: String,
    public_key: String,
    sign_count: i64,
    id: String,
    email: String,
    name: Option<String>,
    status: String,
    created_at: i64,
}

pub async fn auth_verify(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let input: AssertionInput = edge::read_small_json(req).await?;
    if input.kind != "public-key" || input.id != input.raw_id {
        return Err(ApiError::invalid(
            "type",
            "Expected a public-key credential.",
        ));
    }
    let raw_id = decode(&input.raw_id, "raw_id", 1023)?;
    let cdj = decode(
        &input.response.client_data_json,
        "response.client_data_json",
        MAX_CLIENT_DATA,
    )?;
    let ad = decode(
        &input.response.authenticator_data,
        "response.authenticator_data",
        MAX_AUTH_DATA,
    )?;
    let sig = decode(&input.response.signature, "response.signature", 512)?;
    let handle = match input.response.user_handle.as_deref() {
        None | Some("") => None,
        Some(h) => Some(decode(h, "response.user_handle", 64)?),
    };

    let db = db(env)?;
    let now = edge::now_ms();
    let (origin, rp_id) = relying_party(env)?;
    let rp = Rp {
        id: &rp_id,
        origin: &origin,
    };

    let client = parse_client_data(&cdj).map_err(|r| rejected(&format!("{r:?}")))?;
    // The challenge is spent whether or not the rest checks out.
    if !consume_challenge(&db, &client.challenge, "auth", None, now).await? {
        return Err(rejected("challenge_unknown_used_or_expired"));
    }
    let row: Option<LoginRow> = edge::d1::first(
        &db,
        "SELECT p.id AS pid, p.public_key, p.sign_count, a.id, a.email, a.name, a.status, a.created_at \
         FROM passkey p JOIN account a ON a.id = p.account_id WHERE p.credential_id = ?1",
        &[(&b64(&raw_id)).into()],
    )
    .await?;
    let row = row.ok_or_else(|| rejected("unknown_credential"))?;
    if let Some(h) = handle
        && h != row.id.as_bytes()
    {
        return Err(rejected("user_handle_mismatch"));
    }
    let public_key = unb64(&row.public_key).ok_or_else(|| ApiError::internal("stored key"))?;
    let stored = u32::try_from(row.sign_count).unwrap_or(0);
    let count =
        passkey::verify_assertion(&rp, &client.challenge, &public_key, stored, &cdj, &ad, &sig)
            .map_err(|r| rejected(&format!("{r:?}")))?;
    let updated = edge::d1::run(
        &db,
        "UPDATE passkey SET sign_count = ?2, last_used_at = ?3 WHERE id = ?1 AND sign_count <= ?2",
        &[(&row.pid).into(), (count as i64).into(), now.into()],
    )
    .await?;
    if updated != 1 {
        return Err(rejected(&format!("{:?}", Reason::CounterReplay)));
    }
    let account = AccountRow {
        id: row.id,
        email: row.email,
        name: row.name,
        status: row.status,
        created_at: row.created_at,
    };
    signin::issue_session(env, &db, &account, false, now).await
}

#[derive(Deserialize)]
struct CredentialRow {
    credential_id: String,
}

pub async fn register_options(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let a = session_account(req, env).await?;
    let _: Value = edge::read_small_json(req).await?;
    let (_, rp_id) = relying_party(env)?;
    let db = db(env)?;
    let challenge = new_challenge(&db, "register", Some(&a.id), edge::now_ms()).await?;
    let existing: Vec<CredentialRow> = edge::d1::all(
        &db,
        "SELECT credential_id FROM passkey WHERE account_id = ?1",
        &[(&a.id).into()],
    )
    .await?;
    Ok(json!({
        "challenge": challenge, "rp_id": rp_id, "rp_name": "Snapfzz",
        "timeout_ms": TIMEOUT_MS, "user_verification": "required",
        "user": {
            "id": b64(a.id.as_bytes()),
            "name": a.email,
            "display_name": a.name.clone().unwrap_or_else(|| a.email.clone()),
        },
        "exclude_credentials": existing.iter().map(|c| &c.credential_id).collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
struct AttestationResponse {
    client_data_json: String,
    attestation_object: String,
    #[serde(default)]
    transports: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct RegisterInput {
    #[serde(default)]
    name: Option<String>,
    id: String,
    raw_id: String,
    #[serde(rename = "type")]
    kind: String,
    response: AttestationResponse,
}

/// Known transport names only: short, lowercase letters and dashes.
fn clean_transports(t: Option<Vec<String>>) -> Option<String> {
    let kept: Vec<String> = t
        .unwrap_or_default()
        .into_iter()
        .filter(|s| {
            !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
        })
        .take(8)
        .collect();
    (!kept.is_empty()).then(|| kept.join(","))
}

fn registration_failed(r: Reason) -> ApiError {
    ApiError::new(&PASSKEY_REGISTRATION_INVALID, r.message())
}

fn passkey_json(id: &str, name: &str, created_at: i64, last_used_at: Option<i64>) -> Value {
    json!({
        "id": id, "name": name,
        "created_at": time::rfc3339(created_at),
        "last_used_at": last_used_at.map(time::rfc3339),
    })
}

#[derive(Deserialize)]
struct Count {
    n: i64,
}

pub async fn register(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let a = session_account(req, env).await?;
    let input: RegisterInput = edge::read_small_json(req).await?;
    if input.kind != "public-key" || input.id != input.raw_id {
        return Err(ApiError::invalid(
            "type",
            "Expected a public-key credential.",
        ));
    }
    let name = input.name.as_deref().map_or("", str::trim);
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::invalid(
            "name",
            "Name must be at most 60 characters.",
        ));
    }
    let name = if name.is_empty() { "Passkey" } else { name };
    let raw_id = decode(&input.raw_id, "raw_id", 1023)?;
    let cdj = decode(
        &input.response.client_data_json,
        "response.client_data_json",
        MAX_CLIENT_DATA,
    )?;
    let att = decode(
        &input.response.attestation_object,
        "response.attestation_object",
        MAX_ATTESTATION,
    )?;

    let db = db(env)?;
    let now = edge::now_ms();
    let (origin, rp_id) = relying_party(env)?;
    let rp = Rp {
        id: &rp_id,
        origin: &origin,
    };
    let count: Option<Count> = edge::d1::first(
        &db,
        "SELECT COUNT(*) AS n FROM passkey WHERE account_id = ?1",
        &[(&a.id).into()],
    )
    .await?;
    if count.map_or(0, |c| c.n) >= MAX_PASSKEYS {
        return Err(ApiError::of(&TOO_MANY_PASSKEYS));
    }

    let client = parse_client_data(&cdj).map_err(registration_failed)?;
    if !consume_challenge(&db, &client.challenge, "register", Some(&a.id), now).await? {
        return Err(ApiError::new(
            &PASSKEY_REGISTRATION_INVALID,
            "The challenge expired or was already used.",
        ));
    }
    let cred = passkey::verify_registration(&rp, &client.challenge, &cdj, &att)
        .map_err(registration_failed)?;
    if cred.credential_id != raw_id {
        return Err(ApiError::new(
            &PASSKEY_REGISTRATION_INVALID,
            "The credential id does not match the attestation.",
        ));
    }
    let credential_id = b64(&cred.credential_id);
    let dup: Option<Count> = edge::d1::first(
        &db,
        "SELECT COUNT(*) AS n FROM passkey WHERE credential_id = ?1",
        &[(&credential_id).into()],
    )
    .await?;
    if dup.map_or(0, |c| c.n) > 0 {
        return Err(ApiError::of(&PASSKEY_ALREADY_REGISTERED));
    }
    let id = ids::id("pk", &edge::random::<12>()?);
    let transports = clean_transports(input.response.transports);
    edge::d1::run(
        &db,
        "INSERT INTO passkey (id, account_id, credential_id, public_key, alg, sign_count, name, transports, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        &[
            (&id).into(),
            P::S(&a.id),
            (&credential_id).into(),
            (&b64(&cred.public_key)).into(),
            cred.alg.into(),
            (cred.sign_count as i64).into(),
            name.into(),
            transports.as_deref().into(),
            now.into(),
        ],
    )
    .await?;
    Ok(json!({ "passkey": passkey_json(&id, name, now, None) }))
}

#[derive(Deserialize)]
struct ListRow {
    id: String,
    name: String,
    created_at: i64,
    last_used_at: Option<i64>,
}

pub async fn list(req: &Request, env: &Env) -> Result<Value, ApiError> {
    let a = principal(req, env).await?.account;
    let rows: Vec<ListRow> = edge::d1::all(
        &db(env)?,
        "SELECT id, name, created_at, last_used_at FROM passkey WHERE account_id = ?1 ORDER BY created_at DESC",
        &[(&a.id).into()],
    )
    .await?;
    let passkeys: Vec<Value> = rows
        .iter()
        .map(|r| passkey_json(&r.id, &r.name, r.created_at, r.last_used_at))
        .collect();
    Ok(json!({ "passkeys": passkeys }))
}

pub async fn delete(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    let a = authorize_change(req, env, &change("passkeys.delete", &json!({ "id": id }))?).await?;
    let n = edge::d1::run(
        &db(env)?,
        "DELETE FROM passkey WHERE id = ?1 AND account_id = ?2",
        &[id.into(), (&a.id).into()],
    )
    .await?;
    if n != 1 {
        return Err(ApiError::of(&PASSKEY_NOT_FOUND));
    }
    Ok(json!({ "deleted": true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transports_are_filtered() {
        let t = Some(vec![
            "internal".into(),
            "USB".into(),
            "hybrid".into(),
            "".into(),
        ]);
        assert_eq!(clean_transports(t).as_deref(), Some("internal,hybrid"));
        assert_eq!(clean_transports(None), None);
    }

    #[test]
    fn decode_limits() {
        assert!(decode("AQID", "f", 10).is_ok());
        assert!(decode("AQID", "f", 2).is_err());
        assert!(decode("a=", "f", 10).is_err());
    }
}
