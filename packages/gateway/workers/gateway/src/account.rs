//! Calls to the AccountDO (internal-contracts §3).

use fnchain_gateway_core::account::object_name;
use fnchain_gateway_core::{CommitRequest, KeyInfo, ReleaseRequest, ReserveReply, ReserveRequest};
use fnchain_shared_core::{ApiError, internal};
use fnchain_shared_edge as edge;
use serde::Serialize;
use serde_json::Value;
use worker::{Env, Headers, Method, Request, RequestInit};

/// One JSON call on the account's Durable Object: status and body.
async fn call(
    env: &Env,
    who: &KeyInfo,
    path: &str,
    body: &impl Serialize,
) -> Result<(u16, Value), ApiError> {
    let ns = env
        .durable_object("ACCOUNTS")
        .map_err(edge::internal("durable object binding ACCOUNTS"))?;
    let id = ns
        .id_from_name(&object_name(&who.account_id, who.mode))
        .map_err(edge::internal("durable object id"))?;
    let stub = id
        .get_stub()
        .map_err(edge::internal("durable object stub"))?;
    let secret = edge::secret(env, "INTERNAL_SECRET")?;
    let payload = serde_json::to_string(body).map_err(edge::internal("json"))?;
    let headers = Headers::new();
    headers
        .set("Content-Type", "application/json")
        .map_err(edge::internal("header"))?;
    headers
        .set(
            internal::HEADER,
            &internal::sign(
                &secret,
                edge::now_ms(),
                "POST",
                path,
                "",
                payload.as_bytes(),
            ),
        )
        .map_err(edge::internal("header"))?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(payload.into()));
    let req = Request::new_with_init(&format!("https://account.internal{path}"), &init)
        .map_err(edge::internal("request"))?;
    let mut res = stub
        .fetch_with_request(req)
        .await
        .map_err(|e| ApiError::upstream(format!("account: {e}")))?;
    let status = res.status_code();
    let text = res.text().await.unwrap_or_default();
    let value = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(Value::Null)
    };
    Ok((status, value))
}

/// What the AccountDO answered to `/reserve`.
pub enum Reserved {
    Held(ReserveReply),
    /// An error the client sees as is: `insufficient_credits` with `pay_url`,
    /// `rate_limited` with `retry_after_s`, and so on.
    Refused {
        status: u16,
        body: Value,
    },
}

pub async fn reserve(env: &Env, who: &KeyInfo, req: &ReserveRequest) -> Result<Reserved, ApiError> {
    let (status, body) = call(env, who, "/reserve", req).await?;
    if (200..300).contains(&status) {
        let held: ReserveReply = serde_json::from_value(body)
            .map_err(|e| ApiError::upstream(format!("account sent an unexpected reply: {e}")))?;
        return Ok(Reserved::Held(held));
    }
    Ok(Reserved::Refused { status, body })
}

pub async fn commit(env: &Env, who: &KeyInfo, req: &CommitRequest) -> Result<(), ApiError> {
    let (status, _) = call(env, who, "/commit", req).await?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(ApiError::upstream(format!(
            "account commit answered {status}"
        )))
    }
}

pub async fn release(env: &Env, who: &KeyInfo, reservation_id: &str) -> Result<(), ApiError> {
    let req = ReleaseRequest {
        reservation_id: reservation_id.to_string(),
    };
    let (status, _) = call(env, who, "/release", &req).await?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(ApiError::upstream(format!(
            "account release answered {status}"
        )))
    }
}
