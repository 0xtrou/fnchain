//! Step 3 of the lifecycle: key → account. KV first, identity on a miss.

use fnchain_gateway_core::auth::parse_authorization;
use fnchain_gateway_core::{KeyInfo, NegativeCache};
use fnchain_security_edge as security;
use fnchain_shared_core::{ApiError, codes};
use fnchain_shared_edge as edge;
use serde_json::{Value, json};
use std::cell::RefCell;
use worker::{Env, Method, Request};

thread_local! {
    /// Unknown credentials, per isolate (M2). Not in KV: a flood of random keys
    /// would turn into a flood of KV writes.
    static UNKNOWN: RefCell<NegativeCache> = RefCell::new(NegativeCache::default());
}

async fn cached(env: &Env, hash: &str) -> Option<KeyInfo> {
    let kv = env.kv("KEYS").ok()?;
    // A value that does not parse counts as a miss; identity rewrites it.
    kv.get(&format!("key:{hash}"))
        .json::<KeyInfo>()
        .await
        .ok()
        .flatten()
}

async fn lookup(env: &Env, hash: &str, oauth: bool) -> Result<KeyInfo, ApiError> {
    let path = if oauth {
        "/internal/tokens/lookup"
    } else {
        "/internal/keys/lookup"
    };
    let reply = edge::call(
        env,
        edge::InternalCall {
            binding: "AUTH",
            method: Method::Post,
            path: path.into(),
            body: Some(json!({ "hash": hash })),
            headers: vec![],
        },
    )
    .await?;
    let code = reply.body.pointer("/error/code");
    if reply.status == 401
        || code == Some(&Value::from("invalid_key"))
        || code == Some(&Value::from("identity.invalid_token"))
    {
        return Err(ApiError::of(&codes::INVALID_KEY));
    }
    serde_json::from_value(reply.into_result()?)
        .map_err(|e| ApiError::upstream(format!("identity sent an unexpected key record: {e}")))
}

/// A lookup at identity for a credential the cache does not know. Random keys
/// are all different, so the negative cache does not stop a flood of them; the
/// security guard's key-miss limit bounds the lookups one address can cause
/// (ADR-033). Valid keys are in the cache and never reach it.
async fn lookup_limited(
    req: &Request,
    env: &Env,
    hash: &str,
    key: &str,
) -> Result<KeyInfo, ApiError> {
    security::key_miss(req, env, security::Surface::Api).await?;
    lookup(env, hash, fnchain_gateway_core::auth::is_access_token(key)).await
}

/// The account behind the request's Bearer key. Revoked and unknown keys are
/// `invalid_key`; no header is `missing_key`; a banned account is
/// `security.banned` (ADR-033).
pub async fn authenticate(req: &Request, env: &Env) -> Result<KeyInfo, ApiError> {
    let header = req.headers().get("Authorization").ok().flatten();
    let (key, mode) = parse_authorization(header.as_deref())?;
    let pepper = edge::secret(env, "KEY_PEPPER")?;
    let hash = fnchain_identity_core::key_hash(&pepper, &key);
    let now = edge::now_ms();
    if UNKNOWN.with(|u| u.borrow_mut().is_known_bad(&hash, now)) {
        return Err(ApiError::of(&codes::INVALID_KEY));
    }
    // An OAuth entry cached before scopes existed is looked up again.
    let info = match cached(env, &hash).await.filter(|i| !i.is_stale_for(&key)) {
        Some(i) => i,
        None => match lookup_limited(req, env, &hash, &key).await {
            Ok(i) => i,
            Err(e) => {
                if e.code() == codes::INVALID_KEY.code {
                    UNKNOWN.with(|u| u.borrow_mut().remember(&hash, now));
                }
                return Err(e);
            }
        },
    };
    let info = info.accept(mode)?;
    security::refuse_account(env, &info.account_id).await?;
    Ok(info)
}
