//! `fnchain-billing-billing`: plans, checkout, payment webhooks, draws, the free
//! jackpot, benefits, pay links and the admin API for Odoo. `AccountDO` runs in
//! its own Worker, `fnchain-billing-account` (ADR-028); this Worker binds it by
//! `script_name`.
//!
//! One Worker serves the dashboard endpoints (`console-api.md` §4), the admin
//! API and webhooks (§7), and the internal passthrough to `AccountDO`
//! (`internal-contracts.md` §3).

mod admin;
mod changes;
mod checkout;
mod dev;
mod dispute;
mod draws;
mod fulfil;
mod jackpot;
mod odoo;
mod pay;
mod plan_change;
mod provider;
mod push;
mod refund;
mod state;
mod store;
mod tasks;
mod webhooks;

use fnchain_billing_core::view::pricing_view;
use fnchain_shared_core::{ApiError, ApiResult, codes};
use fnchain_shared_edge as edge;
use serde_json::{Value, json};
use worker::{Context, Env, Method, Request, Response, ScheduleContext, ScheduledEvent, event};

pub const DOMAIN: &str = "billing";

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    // First: the edge guard (ADR-033). Polar's webhook is exempt: its sender is
    // authenticated by signature and must never be banned or counted by address.
    let polar_webhook = req.method() == Method::Post && req.path() == "/v1/webhooks/polar";
    if !polar_webhook
        && let Some(res) =
            fnchain_security_edge::guard(&req, &env, &ctx, fnchain_security_edge::Surface::Billing)
                .await
    {
        return Ok(res);
    }
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let path = req.path();
    let method = req.method();
    let result = match edge::check_environment(&env) {
        Ok(()) => route(&mut req, &env, &method, &path, &rid).await,
        Err(e) => Err(e),
    };
    let status = match &result {
        Ok(r) => r.status_code(),
        Err(e) => e.status(),
    };
    let code = result.as_ref().err().map(|e| e.code());
    edge::log(
        DOMAIN,
        "request",
        json!({ "method": method.to_string(), "path": edge::loggable_path(&path), "status": status,
            "code": code, "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    // Events queued by this request go out after the response.
    let env2 = env.clone();
    ctx.wait_until(async move {
        let _ = odoo::flush(&env2).await;
    });
    edge::respond(result, DOMAIN, &rid)
}

/// The platform's only cron trigger: runs the tasks due on this tick (DEC-035).
#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    tasks::run_due(&env, event.schedule() as i64).await;
}

fn ok(rid: &str, status: u16, v: &Value) -> ApiResult<Response> {
    edge::json(status, v, rid).map_err(edge::internal("response"))
}

async fn route(
    req: &mut Request,
    env: &Env,
    method: &Method,
    path: &str,
    rid: &str,
) -> ApiResult<Response> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    if commercial(method, &parts) && !billing_enabled(env) {
        return Err(ApiError::of(
            &fnchain_billing_core::errors::BILLING_DISABLED,
        ));
    }
    match (method, parts.as_slice()) {
        (Method::Get, ["health"]) => ok(
            rid,
            200,
            &json!({ "ok": true, "version": fnchain_shared_core::VERSION }),
        ),
        (Method::Get, ["v1", "pricing"]) => ok(
            rid,
            200,
            &pricing_view(fnchain_shared_core::pricing::Pricing::get(), edge::now_ms()),
        ),
        // The free jackpot (DEC-070): public status, and spins from a website
        // session or the Fnchain CLI.
        (Method::Get, ["v1", "jackpot"]) => ok(rid, 200, &jackpot::status(req, env).await?),
        (Method::Post, ["v1", "jackpot", "spin"]) => ok(rid, 200, &jackpot::spin(req, env).await?),
        (Method::Get, ["v1", "pay", token]) => ok(rid, 200, &pay::info(env, token).await?),
        (Method::Post, ["v1", "pay", token, "checkout"]) => {
            ok(rid, 200, &pay::checkout(env, token).await?)
        }
        (Method::Post, ["v1", "webhooks", "polar"]) => {
            ok(rid, 200, &webhooks::polar_http(req, env).await?)
        }

        (Method::Get, ["dev", "checkout", id]) => dev::page(req, env, id).await,
        (Method::Post, ["dev", "checkout", id] | ["dev", "checkout", id, "pay"]) => {
            dev::pay(req, env, id).await
        }

        (Method::Get, ["v1", "admin", "orders"]) => ok(rid, 200, &admin::orders(req, env).await?),
        (Method::Get, ["v1", "admin", "accounts"]) => {
            ok(rid, 200, &admin::accounts(req, env).await?)
        }
        (Method::Post, ["v1", "admin", "payment-links"]) => {
            ok(rid, 200, &admin::payment_link(req, env).await?)
        }

        (Method::Get, ["internal", "tasks"]) => {
            edge::require_internal(req, env)?;
            let list: Vec<Value> = fnchain_billing_core::tasks::TASKS
                .iter()
                .map(|t| json!({ "task_id": t.id, "every_min": t.every_min }))
                .collect();
            ok(
                rid,
                200,
                &json!({ "tick_min": fnchain_billing_core::tasks::TICK_MIN, "tasks": list }),
            )
        }
        (Method::Post, ["internal", "tasks", task_id]) => {
            edge::require_internal(req, env)?;
            // `now_ms` lets dev runs move time forward; production always uses the clock.
            let now = req
                .url()
                .ok()
                .and_then(|u| {
                    u.query_pairs()
                        .find(|(k, _)| k == "now_ms")
                        .map(|(_, v)| v.to_string())
                })
                .and_then(|v| v.parse::<i64>().ok())
                .filter(|_| provider::dev_enabled(env))
                .unwrap_or_else(edge::now_ms);
            let out = tasks::run(env, task_id, now).await?;
            ok(rid, 200, &json!({ "task_id": task_id, "result": out }))
        }
        // The account's perks as the console shows them, for the Workers that gate a
        // feature on a benefit (the usage read Worker, `logs_export`).
        (Method::Get, ["internal", "perks", account]) => {
            edge::require_internal(req, env)?;
            let state = push::live_state(env, account).await?;
            ok(rid, 200, &state.perks_json())
        }
        (_, ["internal", "do", account, mode, call @ ..]) => {
            passthrough(req, env, account, mode, call, method.clone()).await
        }

        (
            _,
            ["v1", "billing", ..] | ["v1", "benefits"] | ["v1", "draws", ..] | ["dev", "renew"],
        ) => {
            let who = push::session_account(req, env).await?;
            signed_in(req, env, method, &parts, &who, rid).await
        }
        _ => Err(ApiError::of(&codes::NOT_FOUND)),
    }
}

/// Whether billing runs on this deployment. Off unless `BILLING_ENABLED = "1"` (ADR-054).
pub fn billing_enabled(env: &Env) -> bool {
    edge::var(env, "BILLING_ENABLED").is_some_and(|v| v == "1")
}

/// The routes that take money or hand out credits: refused while billing is off.
fn commercial(method: &Method, parts: &[&str]) -> bool {
    *method == Method::Post
        && matches!(
            parts,
            ["v1", "billing", ..]
                | ["v1", "benefits"]
                | ["v1", "draws", ..]
                | ["v1", "jackpot", "spin"]
                | ["v1", "pay", _, "checkout"]
                | ["v1", "webhooks", "polar"]
                | ["v1", "admin", "payment-links"]
        )
}

/// Forward a signed internal call to `AccountDO` (`/reserve`, `/commit`, ...).
async fn passthrough(
    req: &mut Request,
    env: &Env,
    account: &str,
    mode: &str,
    call: &[&str],
    method: Method,
) -> ApiResult<Response> {
    if mode != "live" && mode != "test" {
        return Err(ApiError::invalid("mode", "Use live or test."));
    }
    // The signature covers the body, so it is checked when the body is read.
    let body: Option<Value> = if method == Method::Post {
        Some(edge::read_internal_json(req, env, edge::MAX_SMALL_BODY).await?)
    } else {
        edge::require_internal(req, env)?;
        None
    };
    let path = format!("/{}", call.join("/"));
    let name = format!("{account}:{mode}");
    let ns = env
        .durable_object("ACCOUNTS")
        .map_err(edge::internal("durable object ACCOUNTS"))?;
    let stub = ns
        .get_by_name(&name)
        .map_err(edge::internal("durable object stub"))?;
    let headers = worker::Headers::new();
    headers
        .set("Content-Type", "application/json")
        .map_err(edge::internal("header"))?;
    headers
        .set("X-Fnchain-Account", &name)
        .map_err(edge::internal("header"))?;
    let mut init = worker::RequestInit::new();
    init.with_method(method).with_headers(headers);
    if let Some(b) = &body {
        init.with_body(Some(b.to_string().into()));
    }
    let inner = Request::new_with_init(&format!("https://account.internal{path}"), &init)
        .map_err(edge::internal("request"))?;
    stub.fetch_with_request(inner)
        .await
        .map_err(|e| ApiError::upstream(format!("AccountDO: {e}")))
}

async fn signed_in(
    req: &mut Request,
    env: &Env,
    method: &Method,
    parts: &[&str],
    who: &push::Who,
    rid: &str,
) -> ApiResult<Response> {
    let acc = who.id.as_str();
    let db = push::db(env)?;
    match (method, parts) {
        (Method::Get, ["v1", "billing"]) => ok(rid, 200, &state::billing_state(env, acc).await?),
        (Method::Post, ["v1", "billing", "quote"]) => {
            let input = checkout::read_plan_input(req).await?;
            let q = checkout::quote(env, &db, acc, &input).await?;
            ok(rid, 200, &checkout::quote_json(&q))
        }
        (Method::Post, ["v1", "billing", "checkout"]) => {
            let input = checkout::read_plan_input(req).await?;
            let payload = json!({ "plan_id": input.plan_id, "billing": input.billing.as_str() });
            push::approved(req, env, who, "billing.checkout", payload).await?;
            let (order, q) = checkout::plan_order(env, &db, acc, &input, "dashboard").await?;
            let url = checkout::start(
                env,
                &db,
                &order,
                &who.email,
                &checkout::app_success_url(env, &order.id),
            )
            .await?;
            ok(rid, 200, &checkout::checkout_json(&url, &order, Some(&q)))
        }
        (Method::Post, ["v1", "billing", "topup"]) => {
            let input: checkout::TopupInput = edge::read_small_json(req).await?;
            push::approved(
                req,
                env,
                who,
                "billing.topup",
                json!({ "credits": input.credits.to_string() }),
            )
            .await?;
            let order =
                checkout::topup_order(env, &db, acc, input.credits.mc(), "dashboard").await?;
            let url = checkout::start(
                env,
                &db,
                &order,
                &who.email,
                &checkout::app_success_url(env, &order.id),
            )
            .await?;
            ok(rid, 200, &checkout::checkout_json(&url, &order, None))
        }
        (Method::Get, ["v1", "billing", "plan-change", "quote"]) => {
            let input = plan_change::read_query(req)?;
            ok(rid, 200, &plan_change::quote(env, acc, &input).await?)
        }
        (Method::Post, ["v1", "billing", "plan-change"]) => {
            let input: plan_change::ChangeInput = edge::read_small_json(req).await?;
            let payload = json!({ "plan_id": input.plan_id, "billing": input.billing.as_str() });
            push::approved(req, env, who, "billing.plan_change", payload).await?;
            ok(rid, 200, &plan_change::change(env, acc, &input).await?)
        }
        (Method::Delete, ["v1", "billing", "plan-change"]) => {
            push::approved(req, env, who, "billing.plan_change_cancel", json!({})).await?;
            ok(rid, 200, &plan_change::cancel_scheduled(env, acc).await?)
        }
        (Method::Post, ["v1", "billing", "cancel"]) => {
            push::approved(req, env, who, "billing.cancel", json!({})).await?;
            ok(rid, 200, &state::cancel(env, acc).await?)
        }
        (Method::Get, ["v1", "billing", "orders"]) => {
            let rows = store::orders_for(&db, acc).await?;
            ok(
                rid,
                200,
                &json!({ "orders": rows.iter().map(store::OrderRow::json).collect::<Vec<_>>() }),
            )
        }
        (Method::Get, ["v1", "billing", "ledger"]) => ok(
            rid,
            200,
            &json!({ "ledger": store::ledger_page(&db, acc, 100).await? }),
        ),
        (Method::Get, ["v1", "billing", "invoices"]) => ok(
            rid,
            200,
            &json!({ "invoices": store::invoices_for(&db, acc).await? }),
        ),
        (Method::Put, ["v1", "benefits"]) => {
            ok(rid, 200, &state::set_benefits(req, env, acc).await?)
        }
        (Method::Post, ["v1", "draws", "pull"]) => {
            ok(rid, 200, &draws::pull_many(req, env, acc).await?)
        }
        (Method::Get, ["v1", "draws", "history"]) => ok(rid, 200, &draws::history(env, acc).await?),
        (Method::Post, ["dev", "renew"]) => ok(rid, 200, &dev::renew(env, acc).await?),
        _ => Err(ApiError::of(&codes::NOT_FOUND)),
    }
}
