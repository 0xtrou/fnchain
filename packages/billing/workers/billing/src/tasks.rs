//! Runs the periodic tasks of `snapfzz_billing_core::tasks` (DEC-035): from the
//! single cron trigger, and by id from the signed `POST /internal/tasks/{task_id}`.

use crate::{DOMAIN, fulfil, odoo, push, store};
use serde_json::{Value, json};
use snapfzz_billing_core::tasks::{self, TaskSpec};
use snapfzz_shared_core::{ApiError, ApiResult, codes};
use snapfzz_shared_edge as edge;
use worker::{Env, Method};

/// Run one task by id at `now` (ms). The answer is the task's own summary.
pub async fn run(env: &Env, id: &str, now: i64) -> ApiResult<Value> {
    let Some(task) = tasks::find(id) else {
        return Err(ApiError::new(&codes::NOT_FOUND, format!("no task '{id}'")));
    };
    match task.id {
        "billing.periods" => Ok(json!({ "moved": run_periods(env, now).await? })),
        "billing.odoo_flush" => Ok(json!({ "sent": odoo::flush(env).await? })),
        "billing.cleanup" => store::cleanup(&push::db(env)?, now).await,
        "identity.cleanup" => edge::call(
            env,
            edge::InternalCall {
                binding: "AUTH",
                method: Method::Post,
                path: "/internal/cleanup".into(),
                body: None,
                headers: vec![],
            },
        )
        .await?
        .into_result(),
        other => Err(ApiError::internal(format!("task '{other}' has no runner"))),
    }
}

/// Run every task due on the tick at `scheduled_ms`. One failing task does not stop the others.
pub async fn run_due(env: &Env, scheduled_ms: i64) {
    let due: Vec<&TaskSpec> = tasks::due_at(scheduled_ms).collect();
    for task in due {
        let started = edge::now_ms();
        match run(env, task.id, scheduled_ms).await {
            Ok(out) => edge::log(
                DOMAIN,
                "task_done",
                json!({ "task_id": task.id, "result": out, "latency_ms": edge::now_ms() - started }),
            ),
            Err(e) => edge::log(
                DOMAIN,
                "task_failed",
                json!({ "task_id": task.id, "code": e.code(), "error": e.message }),
            ),
        }
    }
}

/// Move yearly subscriptions into their next month and stop credits for
/// subscriptions that are no longer in force.
async fn run_periods(env: &Env, now: i64) -> ApiResult<i64> {
    let db = push::db(env)?;
    let mut moved = 0;
    for sub in store::due_subscriptions(&db, now, 200).await? {
        match fulfil::run_period(env, &sub, now).await {
            Ok(true) => moved += 1,
            Ok(false) => {}
            Err(e) => edge::log(
                DOMAIN,
                "period_failed",
                json!({ "account_id": sub.account_id, "error": e.message }),
            ),
        }
    }
    Ok(moved)
}
