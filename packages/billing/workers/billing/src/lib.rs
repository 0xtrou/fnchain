//! `snapfzz-billing-billing`: plans, checkout, payment webhooks, draws, benefits,
//! pay links, the admin API for Odoo, and the `AccountDO` Durable Object.
//!
//! One Worker serves the dashboard endpoints (`console-api.md` §4), the admin
//! API and webhooks (§7), and the internal passthrough to `AccountDO`
//! (`internal-contracts.md` §3).

mod admin;
mod checkout;
mod dev;
mod do_account;
mod draws;
mod fulfil;
mod odoo;
mod pay;
mod provider;
mod push;
mod state;
mod store;
mod webhooks;

pub use do_account::AccountDO;

use serde_json::{Value, json};
use snapfzz_billing_core::view::pricing_view;
use snapfzz_shared_core::{ApiError, ApiResult, codes};
use snapfzz_shared_edge as edge;
use worker::{Context, Env, Method, Request, Response, ScheduleContext, ScheduledEvent, event};

pub const DOMAIN: &str = "billing";

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> worker::Result<Response> {
    let rid = edge::request_id(&req);
    let started = edge::now_ms();
    let path = req.path();
    let method = req.method();
    let result = route(&mut req, &env, &method, &path, &rid).await;
    let status = match &result {
        Ok(r) => r.status_code(),
        Err(e) => e.status(),
    };
    let code = result.as_ref().err().map(|e| e.code());
    edge::log(
        DOMAIN,
        "request",
        json!({ "method": method.to_string(), "path": path, "status": status, "code": code,
            "request_id": rid, "latency_ms": edge::now_ms() - started }),
    );
    // Events queued by this request go out after the response.
    let env2 = env.clone();
    ctx.wait_until(async move {
        let _ = odoo::flush(&env2).await;
    });
    edge::respond(result, &rid)
}

#[event(scheduled)]
async fn scheduled(_event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    match run_periods(&env, edge::now_ms()).await {
        Ok(n) => edge::log(DOMAIN, "periods_run", json!({ "moved": n })),
        Err(e) => edge::log(DOMAIN, "periods_failed", json!({ "error": e.message })),
    }
    if let Err(e) = odoo::flush(&env).await {
        edge::log(DOMAIN, "odoo_flush_failed", json!({ "error": e.message }));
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
    match (method, parts.as_slice()) {
        (Method::Get, ["health"]) => ok(
            rid,
            200,
            &json!({ "ok": true, "version": snapfzz_shared_core::VERSION }),
        ),
        (Method::Get, ["v1", "pricing"]) => ok(
            rid,
            200,
            &pricing_view(snapfzz_shared_core::pricing::Pricing::get(), edge::now_ms()),
        ),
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
        (Method::Post, ["v1", "admin", "payment-links"]) => {
            ok(rid, 200, &admin::payment_link(req, env).await?)
        }

        (Method::Post, ["internal", "billing", "run-periods"]) => {
            edge::require_internal(req, env)?;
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
            ok(rid, 200, &json!({ "moved": run_periods(env, now).await? }))
        }
        (_, ["internal", "do", account, mode, call @ ..]) => {
            edge::require_internal(req, env)?;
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
    let body: Option<Value> = if method == Method::Post {
        Some(edge::read_json(req).await?)
    } else {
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
        .set("X-Snapfzz-Account", &name)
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
            let input: checkout::TopupInput = edge::read_json(req).await?;
            let order = checkout::topup_order(env, &db, acc, input.credits, "dashboard").await?;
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
        (Method::Put, ["v1", "billing", "cap"]) => {
            ok(rid, 200, &state::set_cap(req, env, acc).await?)
        }
        (Method::Post, ["v1", "billing", "cancel"]) => {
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
