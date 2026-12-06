//! The job record, its states and what the API shows of it.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use snapfzz_gateway_core::{ReserveReply, ReserveRequest};
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::time::rfc3339;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Running => "running",
            Status::Succeeded => "succeeded",
            Status::Failed => "failed",
            Status::Cancelled => "cancelled",
        }
    }
    pub fn parse(s: &str) -> Option<Status> {
        Some(match s {
            "queued" => Status::Queued,
            "running" => Status::Running,
            "succeeded" => Status::Succeeded,
            "failed" => Status::Failed,
            "cancelled" => Status::Cancelled,
            _ => return None,
        })
    }
    pub fn finished(self) -> bool {
        matches!(self, Status::Succeeded | Status::Failed | Status::Cancelled)
    }
}

/// What the gateway sends to `POST /internal/jobs/submit` (signed): who, what
/// was reserved, and the input.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Submit {
    pub account_id: String,
    pub mode: String,
    pub key_id: String,
    pub request_id: String,
    pub started_ms: i64,
    pub api_id: String,
    pub api_version: u32,
    pub tier: String,
    pub list_credits: i64,
    pub channel: String,
    #[serde(default)]
    pub colo: String,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    /// The reservation request, so that the jobs Worker can ask again when a
    /// free call does not cover the job.
    pub reserve: ReserveRequest,
    pub reservation: ReserveReply,
    pub input: Value,
}

/// A row of table `job`, as the Worker reads it.
#[derive(Debug, Clone, Deserialize)]
pub struct Row {
    pub id: String,
    pub account_id: String,
    pub mode: String,
    pub api_id: String,
    pub api_version: i64,
    pub status: String,
    pub priority: i64,
    pub progress: i64,
    pub units: i64,
    pub request_id: String,
    pub key_id: String,
    pub reservation_id: Option<String>,
    pub credits: i64,
    pub list_credits: i64,
    pub tier: String,
    pub channel: String,
    pub colo: String,
    pub attempts: i64,
    pub summary_json: Option<String>,
    pub result_key: Option<String>,
    pub result_type: Option<String>,
    pub result_bytes: Option<i64>,
    pub result_rows: Option<i64>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub expires_at: i64,
}

impl Row {
    pub fn status(&self) -> Status {
        Status::parse(&self.status).unwrap_or(Status::Failed)
    }
}

/// The answer to the submit call: `202`, with the credits held in millicredits.
pub fn accepted(job_id: &str, priority: bool) -> Value {
    json!({
        "job_id": job_id,
        "status": "queued",
        "priority": priority,
        "poll": format!("/v1/jobs/{job_id}"),
    })
}

/// `GET /v1/jobs/{id}`: status, progress, and on success the summary and the result link.
pub fn view(r: &Row, now: i64) -> Value {
    let mut v = json!({
        "job_id": r.id,
        "api": r.api_id,
        "api_version": r.api_version,
        "status": r.status,
        "progress": r.progress,
        "priority": r.priority == 1,
        "created_at": rfc3339(r.created_at),
        "started_at": r.started_at.map(rfc3339),
        "finished_at": r.finished_at.map(rfc3339),
    });
    let o = v.as_object_mut().expect("object");
    match r.status() {
        Status::Succeeded => {
            o.insert("credits_used".into(), credits_str(r.credits).into());
            if now >= r.expires_at {
                o.insert("result_expired".into(), true.into());
            } else {
                if let Some(s) = r
                    .summary_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                {
                    o.insert("summary".into(), s);
                }
                o.insert(
                    "result".into(),
                    json!({
                        "url": format!("/v1/jobs/{}/result", r.id),
                        "content_type": r.result_type,
                        "bytes": r.result_bytes,
                        "rows": r.result_rows,
                        "expires_at": rfc3339(r.expires_at),
                    }),
                );
            }
        }
        Status::Failed => {
            o.insert(
                "error".into(),
                json!({ "code": r.error_code, "message": r.error_message }),
            );
            o.insert("credits_used".into(), "0".into());
        }
        Status::Cancelled => {
            o.insert("credits_used".into(), "0".into());
        }
        _ => {}
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(status: &str) -> Row {
        Row {
            id: "job_1".into(),
            account_id: "acc_1".into(),
            mode: "live".into(),
            api_id: "evm.merkle.distribution".into(),
            api_version: 1,
            status: status.into(),
            priority: 0,
            progress: 100,
            units: 10,
            request_id: "req_1".into(),
            key_id: "key_1".into(),
            reservation_id: Some("res_1".into()),
            credits: 50,
            list_credits: 50,
            tier: "heavy".into(),
            channel: "http".into(),
            colo: String::new(),
            attempts: 1,
            summary_json: Some(r#"{"root":"0x00"}"#.into()),
            result_key: Some("results/acc_1/job_1.json".into()),
            result_type: Some("application/json".into()),
            result_bytes: Some(10),
            result_rows: Some(2),
            error_code: None,
            error_message: None,
            created_at: 1_000,
            started_at: Some(2_000),
            finished_at: Some(3_000),
            expires_at: 10_000,
        }
    }

    #[test]
    fn statuses_round_trip() {
        for s in ["queued", "running", "succeeded", "failed", "cancelled"] {
            assert_eq!(Status::parse(s).unwrap().as_str(), s);
        }
        assert!(Status::parse("x").is_none());
        assert!(Status::Failed.finished() && !Status::Running.finished());
    }

    #[test]
    fn a_succeeded_job_shows_summary_and_result_until_it_expires() {
        let v = view(&row("succeeded"), 5_000);
        assert_eq!(v["summary"]["root"], "0x00");
        assert_eq!(v["result"]["url"], "/v1/jobs/job_1/result");
        assert_eq!(v["credits_used"], "0.05");
        let late = view(&row("succeeded"), 10_000);
        assert_eq!(late["result_expired"], true);
        assert!(late.get("result").is_none());
    }

    #[test]
    fn a_failed_job_costs_nothing_and_shows_its_error() {
        let mut r = row("failed");
        r.error_code = Some("evm.range_too_dense".into());
        r.error_message = Some("too dense".into());
        let v = view(&r, 5_000);
        assert_eq!(v["error"]["code"], "evm.range_too_dense");
        assert_eq!(v["credits_used"], "0");
        assert!(v.get("result").is_none());
    }
}
