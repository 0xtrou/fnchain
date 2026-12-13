//! `POST /internal/jobs/submit`: the gateway has authenticated the key, resolved
//! the version and held the credits. This validates the input, takes the job
//! into D1 and the queue, and answers `202`. The gateway does not settle the
//! credits of an accepted job: they stay held until the job ends (`run.rs`).

use crate::{QueueMsg, billing, engines, run, store};
use fnchain_gateway_core::ReserveReply;
use fnchain_jobs_core::model::{Submit, accepted};
use fnchain_jobs_core::{DOMAIN, errors, flow};
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::{ApiError, codes};
use fnchain_shared_edge as edge;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use worker::{Env, MessageBuilder, Request, Response};

/// A 202 with the credits this job holds, in millicredits, for the gateway's headers.
fn answer(body: &Value, credits: i64, rid: &str) -> Result<Response, ApiError> {
    let res = edge::json(202, body, rid).map_err(edge::internal("response"))?;
    res.headers()
        .set("X-Fnchain-Credits-Mc", &credits.to_string())
        .map_err(edge::internal("header"))?;
    Ok(res)
}

fn input_hash(api: &str, version: u32, input: &Value) -> String {
    let mut h = Sha256::new();
    h.update(format!("{api}@{version}\n").as_bytes());
    h.update(input.to_string().as_bytes());
    hex::encode(h.finalize())
}

pub async fn handle(req: &mut Request, env: &Env, rid: &str) -> Result<Response, ApiError> {
    let s: Submit = edge::read_internal_json(req, env, 2 * edge::MAX_BODY).await?;
    let db = store::db(env)?;
    let engines = engines();
    let local = engines
        .iter()
        .find_map(|e| e.get(&s.api_id, s.api_version))
        .filter(|a| a.is_job());

    // Cheap checks first: nothing is written for an input that cannot run. A job API whose
    // engine lives only on the engine host (ADR-045) is checked there.
    let plan = match (
        local,
        crate::host::origin_for(env, &s.api_id, s.api_version),
    ) {
        (Some(api), _) => api.job_validate(&s.input)?,
        (None, Some(origin)) => {
            crate::host::validate(
                env,
                &origin,
                &s.request_id,
                &s.api_id,
                s.api_version,
                &s.input,
            )
            .await?
        }
        (None, None) => return Err(ApiError::of(&codes::API_NOT_AVAILABLE)),
    };
    let now = edge::now_ms();
    // The size of a job that reads uploads is the rows counted when they came in.
    let mut units = plan.units;
    for u in &plan.uploads {
        match store::upload(&db, u, &s.account_id, &s.mode, now).await? {
            Some((_, rows)) => units += rows,
            None => return Err(ApiError::of(&errors::UPLOAD_NOT_FOUND).with_field("upload_id")),
        }
    }

    let hash = input_hash(&s.api_id, s.api_version, &s.input);
    if let Some(key) = s.idempotency_key.as_deref() {
        if !flow::idempotency_key_valid(key) {
            return Err(ApiError::of(&errors::INVALID_IDEMPOTENCY_KEY));
        }
        if let Some((old, old_hash)) =
            store::by_idempotency(&db, &s.account_id, &s.mode, key).await?
        {
            if old_hash != hash {
                return Err(ApiError::of(&errors::IDEMPOTENCY_CONFLICT));
            }
            // The same job again: give the credits held for this repeat back.
            let held = &s.reservation.reservation_id;
            billing::release_held(env, &s.account_id, &s.mode, held, &s.request_id).await;
            return answer(&accepted(&old.id, old.priority == 1), 0, rid);
        }
    }
    if store::active_count(&db, &s.account_id, &s.mode).await? >= flow::MAX_ACTIVE_PER_ACCOUNT {
        return Err(ApiError::of(&errors::TOO_MANY_ACTIVE).with("retry_after_s", 30));
    }

    // A monthly free call covers a job up to its row limit; a bigger one pays in credits.
    let mut reservation: ReserveReply = s.reservation.clone();
    if flow::needs_paid_rerun(Pricing::get(), reservation.free_ref.as_deref(), units) {
        let held = &s.reservation.reservation_id;
        billing::release_held(env, &s.account_id, &s.mode, held, &s.request_id).await;
        let body = billing::reserve_paid(env, &s.reserve, &s.account_id, &s.mode).await?;
        reservation = serde_json::from_value(body)
            .map_err(|e| ApiError::upstream(format!("account sent an unexpected reply: {e}")))?;
    }

    let id = run::new_id("job")?;
    let input_json = s.input.to_string();
    store::insert(
        &db,
        &store::NewJob {
            id: &id,
            account_id: &s.account_id,
            mode: &s.mode,
            api_id: &s.api_id,
            api_version: i64::from(s.api_version),
            priority: reservation.priority,
            units,
            input_json: &input_json,
            input_hash: &hash,
            request_id: &s.request_id,
            idempotency_key: s.idempotency_key.as_deref(),
            key_id: &s.key_id,
            reservation_id: &reservation.reservation_id,
            credits: reservation.credits,
            list_credits: s.list_credits,
            tier: &s.tier,
            channel: &s.channel,
            colo: &s.colo,
            now,
            expires_at: now + flow::RESULT_TTL_MS,
        },
    )
    .await?;

    let msg = QueueMsg { job_id: id.clone() };
    let sent = if reservation.priority {
        match env.queue("JOBS_PRIORITY") {
            Ok(q) => q.send(msg).await.map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        }
    } else {
        match env.queue("JOBS") {
            Ok(q) => q
                .send(
                    MessageBuilder::new(msg)
                        .delay_seconds(flow::STANDARD_DELAY_S)
                        .build(),
                )
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        }
    };
    if let Err(e) = sent {
        edge::log(
            DOMAIN,
            "queue_failed",
            json!({ "job_id": id, "message": e }),
        );
        if let Some(row) = store::get(&db, &id).await? {
            let err = ApiError::of(&errors::QUEUE_UNAVAILABLE);
            run::finish_err(env, &db, &row, &err).await?;
        }
        return Err(ApiError::of(&errors::QUEUE_UNAVAILABLE));
    }
    edge::log(
        DOMAIN,
        "submitted",
        json!({ "job_id": id, "api": s.api_id, "units": units, "priority": reservation.priority,
            "credits_mc": reservation.credits, "request_id": s.request_id, "account_id": s.account_id }),
    );
    answer(
        &accepted(&id, reservation.priority),
        reservation.credits,
        rid,
    )
}
