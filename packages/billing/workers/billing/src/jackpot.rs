//! The free public jackpot (DEC-070, ADR-046): `GET /v1/jackpot` (public, with
//! the caller's limits when signed in) and `POST /v1/jackpot/spin`. The pot
//! follows how the caller signed in: a website session spins the human pot, the
//! Snapfzz CLI (`snapfzz auth login`) the agent pot. The spin itself runs in the
//! caller's AccountDO (`do_account/jackpot.rs`), which keeps one account's spins
//! in order and credits the win.

use crate::push::{self, Who};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::errors::{
    JACKPOT_DISPOSABLE_EMAIL, JACKPOT_EMAIL_NOT_VERIFIED, JACKPOT_SAME_MAILBOX,
    JACKPOT_WRONG_CHANNEL,
};
use snapfzz_billing_core::jackpot::{
    CLIENT_IP_HEADER, CLIENT_IP_SIG_HEADER, Channel, Jackpot, client_ip_ok, mask_email, sql,
};
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::time::rfc3339;
use snapfzz_shared_core::{ApiError, ApiResult, codes, ids};
use snapfzz_shared_edge::{self as edge, d1};
use worker::{Env, Method, Request};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpinBody {
    /// Optional: the pot the caller expects. It must match the channel.
    #[serde(default)]
    pot: Option<String>,
}

#[derive(Deserialize)]
struct PotRow {
    id: String,
    total: i64,
    remaining: i64,
}

#[derive(Deserialize)]
struct WinRow {
    pot_id: String,
    awarded: i64,
    winner: String,
    created_at: i64,
}

#[derive(Deserialize)]
struct MineRow {
    id: String,
    pot_id: String,
    prize: i64,
    awarded: i64,
    created_at: i64,
    expires_at: i64,
}

/// API keys cannot spin: only a website session or the CLI connection.
fn is_api_key(token: &str) -> bool {
    token.starts_with("snapfzz_live_") || token.starts_with("snapfzz_test_")
}

/// The refusal for an account identity gives no free grants (DEC-072). An unknown reason, or an
/// identity Worker that does not say, is treated like a disposable address: no spin.
fn free_grants_refusal(block: Option<&str>) -> Option<ApiError> {
    match block? {
        "same_mailbox" => Some(ApiError::of(&JACKPOT_SAME_MAILBOX)),
        _ => Some(ApiError::of(&JACKPOT_DISPOSABLE_EMAIL)),
    }
}

fn channel_of(who: &Who) -> Channel {
    if who.cli_grant.is_some() {
        Channel::Cli
    } else {
        Channel::Web
    }
}

/// The pot id from its D1 key, for this jackpot only.
fn pot_of<'a>(j: &Jackpot, key: &'a str) -> Option<&'a str> {
    key.strip_prefix(j.id.as_str())?.strip_prefix(':')
}

/// The idempotency key: the client's `Idempotency-Key`, or a fresh one.
fn spin_key(req: &Request) -> ApiResult<String> {
    let given = req.headers().get("Idempotency-Key").ok().flatten();
    match given.map(|k| k.trim().to_string()) {
        Some(k)
            if !k.is_empty()
                && k.len() <= 64
                && k.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') =>
        {
            Ok(k)
        }
        Some(_) => Err(ApiError::invalid(
            "Idempotency-Key",
            "Use up to 64 letters, digits, dashes or underscores.",
        )),
        None => Ok(ids::id("spinkey", &edge::random::<12>()?)),
    }
}

/// The visitor's address as the web app's server forwards it, when signed with
/// `CLIENT_IP_SECRET`. Without it every website spin would count against the
/// web app's own address.
fn forwarded_ip(req: &Request, env: &Env) -> Option<String> {
    let h = |name: &str| req.headers().get(name).ok().flatten();
    let ip = h(CLIENT_IP_HEADER)?.trim().to_string();
    let sig = h(CLIENT_IP_SIG_HEADER)?;
    let secret = edge::secret(env, "CLIENT_IP_SECRET").ok()?;
    client_ip_ok(&secret, &ip, sig.trim(), edge::now_ms()).then_some(ip)
}

/// A keyed hash of the caller's address, for the per-address cap. The address
/// itself is never stored.
fn ip_hash(req: &Request, env: &Env) -> ApiResult<String> {
    let ip = forwarded_ip(req, env)
        .or_else(|| edge::client_ip(req))
        .unwrap_or_else(|| "local".into());
    let secret = edge::secret(env, "INTERNAL_SECRET")?;
    Ok(snapfzz_identity_core::key_hash(
        &secret,
        &format!("jackpot-ip:{ip}"),
    ))
}

async fn pots_json(env: &Env, j: &Jackpot) -> ApiResult<(Value, Value)> {
    let db = push::db(env)?;
    let keys: Vec<String> = j.pots.iter().map(|p| j.pot_key(&p.id)).collect();
    let rows: Vec<PotRow> = d1::all(
        &db,
        sql::POTS,
        &[
            keys.first().map(String::as_str).into(),
            keys.get(1).map(String::as_str).into(),
        ],
    )
    .await?;
    let (mut total, mut left) = (0i64, 0i64);
    let pots: Vec<Value> = j
        .pots
        .iter()
        .map(|p| {
            let key = j.pot_key(&p.id);
            let row = rows.iter().find(|r| r.id == key);
            let t = row.map_or(p.credits.mc(), |r| r.total);
            let r = row.map_or(p.credits.mc(), |r| r.remaining);
            total += t;
            left += r;
            json!({ "id": p.id, "name": p.name, "channel": p.channel, "total": credits_str(t),
                "remaining": credits_str(r), "empty": r <= 0 })
        })
        .collect();
    Ok((
        json!(pots),
        json!({ "total": credits_str(total), "remaining": credits_str(left) }),
    ))
}

async fn recent_json(env: &Env, j: &Jackpot) -> ApiResult<Value> {
    let db = push::db(env)?;
    let rows: Vec<WinRow> = d1::all(
        &db,
        sql::RECENT,
        &[j.starts_ms().into(), j.recent_wins.into()],
    )
    .await?;
    Ok(json!(
        rows.iter()
            .filter_map(|r| pot_of(j, &r.pot_id).map(|pot| json!({
                "winner": r.winner, "credits": credits_str(r.awarded), "pot": pot,
                "created_at": rfc3339(r.created_at),
            })))
            .collect::<Vec<_>>()
    ))
}

/// The caller's limits and the wins whose credits have not expired yet.
async fn you_json(env: &Env, j: &Jackpot, who: &Who, now: i64) -> ApiResult<Value> {
    let channel = channel_of(who);
    let state = push::do_call(env, &who.id, "live", Method::Get, "/jackpot-state", None).await?;
    let db = push::db(env)?;
    let rows: Vec<MineRow> = d1::all(
        &db,
        sql::MINE,
        &[(&who.id).into(), (now - j.expiry_ms()).into()],
    )
    .await?;
    let wins: Vec<Value> = rows
        .iter()
        .filter(|r| r.expires_at > now)
        .filter_map(|r| {
            pot_of(j, &r.pot_id).map(|pot| json!({
                "id": r.id, "pot": pot, "prize": credits_str(r.prize), "credits": credits_str(r.awarded),
                "created_at": rfc3339(r.created_at), "expires_at": rfc3339(r.expires_at),
            }))
        })
        .collect();
    Ok(json!({
        "channel": channel,
        "pot": j.pot_for(channel).map(|p| p.id.clone()),
        "email_verified": who.email_verified,
        "free_grants": who.free_grants_block.is_none(),
        "free_grants_block": who.free_grants_block,
        "spins_left_today": state.get("spins_left_today").cloned().unwrap_or(Value::Null),
        "next_spin_at": state.get("next_spin_at").cloned().unwrap_or(Value::Null),
        "wins": wins,
    }))
}

/// `GET /v1/jackpot`. Public; a valid session or CLI token adds `you`.
pub async fn status(req: &Request, env: &Env) -> ApiResult<Value> {
    let j = Jackpot::get();
    let now = edge::now_ms();
    let (pots, total) = pots_json(env, j).await?;
    let recent = recent_json(env, j).await?;
    // A signed-out visitor, an API key or an expired session still sees the pots.
    let you = match edge::bearer(req) {
        Some(t) if !is_api_key(&t) => match push::session_account(req, env).await {
            Ok(who) => Some(you_json(env, j, &who, now).await?),
            Err(_) => None,
        },
        _ => None,
    };
    Ok(json!({
        "id": j.id, "name": j.name, "open": j.open_at(now),
        "starts_at": j.starts_at, "ends_at": j.ends_at,
        "daily_spins": j.daily_spins, "cooldown_minutes": j.cooldown_minutes,
        "credit_expiry_hours": j.credit_expiry_hours,
        "total": total, "pots": pots,
        "prizes": j.prizes.iter().map(|p| json!({ "credits": credits_str(p.credits.mc()), "weight": p.weight, "rarity": p.rarity })).collect::<Vec<_>>(),
        "recent": recent,
        "you": you,
    }))
}

/// `POST /v1/jackpot/spin`.
pub async fn spin(req: &mut Request, env: &Env) -> ApiResult<Value> {
    let token = edge::bearer(req).ok_or_else(|| ApiError::of(&codes::INVALID_SESSION))?;
    if is_api_key(&token) {
        return Err(ApiError::new(
            &JACKPOT_WRONG_CHANNEL,
            "API keys cannot spin. Spin on the website, or run snapfzz jackpot spin after snapfzz auth login.",
        ));
    }
    let who = push::session_account(req, env).await?;
    if !who.email_verified {
        return Err(ApiError::of(&JACKPOT_EMAIL_NOT_VERIFIED));
    }
    if let Some(e) = free_grants_refusal(who.free_grants_block.as_deref()) {
        return Err(e);
    }
    let body: SpinBody = edge::read_small_json(req).await?;
    let j = Jackpot::get();
    let channel = channel_of(&who);
    let pot = j
        .pot_for(channel)
        .ok_or_else(|| ApiError::of(&JACKPOT_WRONG_CHANNEL))?;
    if let Some(asked) = body.pot.as_deref()
        && asked != pot.id
    {
        let msg = match channel {
            Channel::Web => {
                "The website spins the human pot. Agents spin with snapfzz jackpot spin."
            }
            Channel::Cli => "The Snapfzz CLI spins the agent pot. People spin on the website.",
        };
        return Err(ApiError::new(&JACKPOT_WRONG_CHANNEL, msg).with_field("pot"));
    }
    let input = json!({
        "key": spin_key(req)?, "channel": channel, "connection_id": who.cli_grant,
        "ip_hash": ip_hash(req, env)?, "winner": mask_email(&who.email),
    });
    push::do_call(
        env,
        &who.id,
        "live",
        Method::Post,
        "/jackpot-spin",
        Some(input),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_keys_are_recognised() {
        assert!(is_api_key("snapfzz_live_abc"));
        assert!(is_api_key("snapfzz_test_abc"));
        assert!(!is_api_key("snapfzzo_abc"));
        assert!(!is_api_key("v1.session"));
    }

    #[test]
    fn accounts_without_free_grants_cannot_spin() {
        assert!(free_grants_refusal(None).is_none());
        let e = free_grants_refusal(Some("disposable_email")).unwrap();
        assert_eq!(e.code(), "jackpot.disposable_email");
        assert_eq!(e.status(), 403);
        let e = free_grants_refusal(Some("same_mailbox")).unwrap();
        assert_eq!(e.code(), "jackpot.same_mailbox");
        let e = free_grants_refusal(Some("unknown")).unwrap();
        assert_eq!(e.code(), "jackpot.disposable_email");
    }

    #[test]
    fn pot_keys_belong_to_this_jackpot() {
        let j = Jackpot::get();
        assert_eq!(pot_of(j, &j.pot_key("human")), Some("human"));
        assert_eq!(pot_of(j, "old-jackpot:human"), None);
    }
}
