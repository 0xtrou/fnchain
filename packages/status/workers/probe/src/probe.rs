//! `StatusDO`: one Durable Object (name `main`) whose alarm runs the probe once
//! a minute. An alarm, not a cron trigger: the platform keeps a single cron
//! (DEC-035) and the finest cron step there is 15 minutes (ADR-030).

use crate::store;
use futures::future::{Either, join_all, select};
use serde_json::json;
use snapfzz_shared_core::ApiResult;
use snapfzz_shared_edge as edge;
use snapfzz_status_core::check::{Check, Probe, Run, State};
use snapfzz_status_core::component::{COMPONENTS, Component, TIMEOUT_MS, url};
use snapfzz_status_core::{DOMAIN, MINUTE_MS, floor};
use std::time::Duration;
use worker::{
    Delay, DurableObject, Env, Fetch, Headers, Method, Request, RequestInit, RequestRedirect,
    Response, State as DoState, durable_object,
};

#[durable_object]
pub struct StatusDO {
    state: DoState,
    env: Env,
}

/// One GET over the public URL, timed to the response headers. Redirects are
/// not followed: a redirect is not the page.
async fn probe(origin: &str, c: &Component) -> Probe {
    let started = edge::now_ms();
    let send = async {
        let h = Headers::new();
        h.set("User-Agent", "snapfzz-status-probe/1").ok()?;
        h.set("Cache-Control", "no-cache").ok()?;
        let mut init = RequestInit::new();
        init.with_method(Method::Get)
            .with_headers(h)
            .with_redirect(RequestRedirect::Manual);
        let req = Request::new_with_init(&url(origin, c), &init).ok()?;
        Fetch::Request(req)
            .send()
            .await
            .ok()
            .map(|r| r.status_code())
    };
    let timeout = Delay::from(Duration::from_millis(u64::from(TIMEOUT_MS)));
    futures::pin_mut!(send, timeout);
    let status = match select(send, timeout).await {
        Either::Left((s, _)) => s,
        Either::Right(_) => None,
    };
    let ms = (edge::now_ms() - started).clamp(0, i64::from(u32::MAX)) as u32;
    Probe { status, ms }
}

impl StatusDO {
    /// Wake at the start of the next minute.
    async fn schedule_next(&self) -> worker::Result<()> {
        let now = edge::now_ms();
        let next = floor(now, MINUTE_MS) + MINUTE_MS;
        self.state.storage().set_alarm((next - now).max(1)).await
    }

    /// Set the alarm if none is set. Returns whether it had to.
    async fn arm(&self) -> worker::Result<bool> {
        let current = self.state.storage().get_alarm().await?;
        if current.is_some() {
            return Ok(false);
        }
        self.schedule_next().await?;
        edge::log(DOMAIN, "alarm_armed", json!({}));
        Ok(true)
    }

    /// Check every component whose origin is configured, then store the run.
    async fn run_once(&self) -> ApiResult<()> {
        let started = edge::now_ms();
        let minute = floor(started, MINUTE_MS);
        let targets: Vec<(&Component, String)> = COMPONENTS
            .iter()
            .filter_map(|c| edge::var(&self.env, c.origin_var).map(|o| (c, o)))
            .collect();
        let probes = join_all(targets.iter().map(|(c, o)| probe(o, c))).await;
        let checks: Vec<Check> = targets
            .iter()
            .zip(probes)
            .map(|((c, _), p)| Check::new(c, p))
            .collect();
        let run = Run { minute, checks };
        let rec = store::record(&store::db(&self.env)?, &run).await?;
        let not_up: Vec<serde_json::Value> = run
            .checks
            .iter()
            .filter(|c| c.st != State::Up)
            .map(|c| json!({ "component": c.c, "status": c.s, "ms": c.ms, "state": c.st }))
            .collect();
        edge::log(
            DOMAIN,
            "probe_run",
            json!({ "minute": minute, "checks": run.checks.len(), "not_up": not_up, "duplicate": rec.duplicate,
                    "opened": rec.opened, "closed": rec.closed, "hours_rolled": rec.hours, "days_rolled": rec.days,
                    "took_ms": edge::now_ms() - started }),
        );
        Ok(())
    }
}

impl DurableObject for StatusDO {
    fn new(state: DoState, env: Env) -> Self {
        StatusDO { state, env }
    }

    /// `/arm` sets the alarm if it is missing; `/run` runs one probe now.
    async fn fetch(&self, req: Request) -> worker::Result<Response> {
        match req.path().as_str() {
            "/arm" => Response::from_json(&json!({ "armed": self.arm().await? })),
            "/run" => {
                self.arm().await?;
                match self.run_once().await {
                    Ok(()) => Response::from_json(&json!({ "ok": true })),
                    Err(e) => {
                        edge::log(
                            DOMAIN,
                            "probe_failed",
                            json!({ "code": e.code(), "message": e.message }),
                        );
                        Response::error("probe failed", 500)
                    }
                }
            }
            _ => Response::error("not found", 404),
        }
    }

    async fn alarm(&self) -> worker::Result<Response> {
        // The next alarm is set first, so a failing run never stops the schedule.
        if let Err(e) = self.schedule_next().await {
            edge::log(
                DOMAIN,
                "schedule_failed",
                json!({ "message": e.to_string() }),
            );
        }
        if let Err(e) = self.run_once().await {
            edge::log(
                DOMAIN,
                "probe_failed",
                json!({ "code": e.code(), "message": e.message }),
            );
        }
        Response::ok("ok")
    }
}
