//! Settling a job: the AccountDO (through the billing Worker's signed
//! passthrough) and the one raw usage event, like a synchronous call (ADR-015).

use serde_json::{Value, json};
use snapfzz_gateway_core::ReserveRequest;
use snapfzz_gateway_core::event::{Finished, raw_event};
use snapfzz_jobs_core::DOMAIN;
use snapfzz_jobs_core::model::Row;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_core::event::{Channel, Mode};
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_edge as edge;
use worker::{Env, Method};

/// One call on the account's DO: `reserve`, `commit` or `release`.
pub async fn account_call(
    env: &Env,
    account: &str,
    mode: &str,
    call: &str,
    body: Value,
) -> Result<(u16, Value), ApiError> {
    let reply = edge::call(
        env,
        edge::InternalCall {
            binding: "BILLING",
            method: Method::Post,
            path: format!("/internal/do/{account}/{mode}/{call}"),
            body: Some(body),
            headers: vec![],
        },
    )
    .await?;
    Ok((reply.status, reply.body))
}

/// Keep the credits: the job succeeded. A reservation that is gone (held
/// longer than `HOLD_MS`) means the DO already put the credits back; the job's
/// result stays, and the log says so.
pub async fn commit(env: &Env, r: &Row, latency_ms: i64) {
    let Some(res) = &r.reservation_id else { return };
    let body = json!({ "reservation_id": res, "status": 200, "latency_ms": latency_ms });
    settle(env, r, "commit", body).await;
}

/// Whether a job's credits are still held when an attempt starts.
#[derive(Debug, PartialEq, Eq)]
pub enum Hold {
    /// Held, and held for the whole attempt.
    Held,
    /// Already released (the alarm freed them while the job waited): the job must not run.
    Gone,
    /// The account did not answer: try again later.
    Unknown,
}

/// Read an `extend` answer of the account: only `reservation_not_found` says the hold is gone.
pub fn hold_from(answer: &Result<(u16, Value), ApiError>) -> Hold {
    match answer {
        Ok((s, _)) if (200..300).contains(s) => Hold::Held,
        Ok((404, b))
            if b.pointer("/error/code").and_then(Value::as_str)
                == Some("billing.reservation_not_found") =>
        {
            Hold::Gone
        }
        _ => Hold::Unknown,
    }
}

/// Make sure the job's credits are held for an attempt before it runs (a job that waited longer
/// than its first hold would otherwise run, and settle, for free).
pub async fn hold(env: &Env, r: &Row) -> Hold {
    let Some(res) = &r.reservation_id else {
        return Hold::Held;
    };
    let out = account_call(
        env,
        &r.account_id,
        &r.mode,
        "extend",
        json!({ "reservation_id": res, "hold_ms": snapfzz_jobs_core::flow::RUN_HOLD_MS }),
    )
    .await;
    let h = hold_from(&out);
    if h == Hold::Unknown {
        log_failure(&out, &r.request_id, "extend");
    }
    h
}

/// Give the credits back: the job failed or was cancelled.
pub async fn release(env: &Env, r: &Row) {
    let Some(res) = &r.reservation_id else { return };
    release_held(env, &r.account_id, &r.mode, res, &r.request_id).await;
}

/// Give back a reservation by id (a repeated submit, or a free call replaced by a paid one).
pub async fn release_held(
    env: &Env,
    account: &str,
    mode: &str,
    reservation_id: &str,
    request_id: &str,
) {
    let out = account_call(
        env,
        account,
        mode,
        "release",
        json!({ "reservation_id": reservation_id }),
    )
    .await;
    log_failure(&out, request_id, "release");
}

async fn settle(env: &Env, r: &Row, call: &str, body: Value) {
    let out = account_call(env, &r.account_id, &r.mode, call, body).await;
    log_failure(&out, &r.request_id, call);
}

fn log_failure(out: &Result<(u16, Value), ApiError>, request_id: &str, call: &str) {
    let failed = match out {
        Ok((s, _)) if (200..300).contains(s) => None,
        Ok((s, b)) => Some(format!(
            "{s} {}",
            b.pointer("/error/code")
                .and_then(Value::as_str)
                .unwrap_or("")
        )),
        Err(e) => Some(e.message.clone()),
    };
    if let Some(why) = failed {
        edge::log(
            DOMAIN,
            "settle_failed",
            json!({ "request_id": request_id, "call": call, "why": why }),
        );
    }
}

/// Reserve again, paying in credits. Used when a monthly free call does not
/// cover the size of the job. The id differs from the first reservation's.
pub async fn reserve_paid(
    env: &Env,
    first: &ReserveRequest,
    account: &str,
    mode: &str,
) -> Result<Value, ApiError> {
    let mut again = first.clone();
    again.request_id = format!("{}.paid", first.request_id);
    again.no_free = true;
    let (status, body) = account_call(env, account, mode, "reserve", json!(again)).await?;
    if (200..300).contains(&status) {
        Ok(body)
    } else {
        Err(edge::remote_error(status, &body))
    }
}

/// The raw event of a finished job: its status is the job's outcome, so a
/// failed job counts as a failed call and costs nothing.
pub async fn emit(env: &Env, r: &Row, status: u16, error_code: Option<&str>, now: i64) {
    let channel = match r.channel.as_str() {
        "mcp" => Channel::Mcp,
        "x402" => Channel::X402,
        _ => Channel::Http,
    };
    let ev = raw_event(&Finished {
        request_id: &r.request_id,
        started_ms: r.created_at,
        now_ms: now,
        account_id: &r.account_id,
        key_id: &r.key_id,
        mode: Mode::parse(&r.mode).unwrap_or(Mode::Live),
        api_id: &r.api_id,
        api_version: r.api_version as u32,
        tier: &r.tier,
        status,
        error_code,
        credits_list: r.list_credits,
        pricing_version: &Pricing::get().version,
        reservation_id: r.reservation_id.as_deref(),
        channel,
        colo: &r.colo,
        exchange: None,
    });
    let sent = match env.queue("EVENTS") {
        Ok(q) => q.send(&ev).await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    if let Err(e) = sent {
        edge::log(
            DOMAIN,
            "event_lost",
            json!({ "job_id": r.id, "request_id": r.request_id, "message": e }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(code: &str) -> Value {
        json!({ "error": { "code": code } })
    }

    #[test]
    fn only_a_missing_reservation_stops_a_job() {
        assert_eq!(hold_from(&Ok((200, json!({})))), Hold::Held);
        assert_eq!(
            hold_from(&Ok((404, err("billing.reservation_not_found")))),
            Hold::Gone
        );
        assert_eq!(hold_from(&Ok((404, err("not_found")))), Hold::Unknown);
        assert_eq!(hold_from(&Ok((503, Value::Null))), Hold::Unknown);
        assert_eq!(
            hold_from(&Err(ApiError::upstream("account down"))),
            Hold::Unknown
        );
    }
}
