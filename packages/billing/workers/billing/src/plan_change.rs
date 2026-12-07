//! Plan changes on the one subscription an account has (ADR-049).
//!
//! `GET /v1/billing/plan-change/quote`, `POST /v1/billing/plan-change` and
//! `DELETE /v1/billing/plan-change` (the scheduled downgrade). An upgrade is
//! Polar's subscription update with `proration_behavior: invoice`: Polar
//! charges the prorated difference now, the plan switches now, and the
//! `subscription_update` order grants the extra credits once its amount is
//! checked against our own quote. A downgrade uses `next_period`: Polar holds
//! it as `pending_update` and the cycle order on the new product applies it.
//! The dev provider plays Polar's part with the same webhook.

use crate::changes::{self, ChangeRow};
use crate::store::{self, OrderRow, SubRow};
use crate::{dev, fulfil, provider, push, state};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::entitlements::in_force;
use snapfzz_billing_core::errors::{ALREADY_SUBSCRIBED, NO_SCHEDULED_CHANGE, UNKNOWN_PLAN};
use snapfzz_billing_core::plan_change::{
    Direction, UpgradeQuote, Window, direction, upgrade_quote,
};
use snapfzz_billing_core::polar::{self, PaidOrder, SubscriptionUpdate};
use snapfzz_billing_core::quote::Billing;
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::time::{add_months, rfc3339};
use snapfzz_shared_core::{ApiError, ApiResult, codes};
use snapfzz_shared_edge as edge;
use worker::{D1Database, Env, Request};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeInput {
    pub plan_id: String,
    pub billing: Billing,
}

/// `?plan_id=pro&billing=month` of the quote.
pub fn read_query(req: &Request) -> ApiResult<ChangeInput> {
    let url = req.url().map_err(edge::internal("url"))?;
    let get = |k: &str| {
        url.query_pairs()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.to_string())
    };
    let plan_id = get("plan_id").ok_or_else(|| ApiError::invalid("plan_id", "Give plan_id."))?;
    let billing = get("billing")
        .as_deref()
        .and_then(Billing::parse)
        .ok_or_else(|| ApiError::invalid("billing", "Use month or year."))?;
    Ok(ChangeInput { plan_id, billing })
}

fn months(b: Billing) -> i64 {
    b.months()
}

/// The subscription a change applies to, and which way it goes.
async fn context(
    db: &D1Database,
    account: &str,
    input: &ChangeInput,
) -> ApiResult<(SubRow, Direction)> {
    let now = edge::now_ms();
    let p = Pricing::get();
    if p.plan(&input.plan_id).is_none() {
        return Err(ApiError::of(&UNKNOWN_PLAN).with_field("plan_id"));
    }
    let sub = store::subscription(db, account)
        .await?
        .filter(|s| s.status != "canceled" && in_force(&s.view(), now) && s.provider_ref.is_some())
        .ok_or_else(|| ApiError::of(&codes::NO_SUBSCRIPTION))?;
    let from_billing = Billing::parse(&sub.billing).unwrap_or(Billing::Month);
    let dir = direction(
        p,
        (&sub.plan_id, from_billing),
        (&input.plan_id, input.billing),
    )
    .ok_or_else(|| ApiError::of(&ALREADY_SUBSCRIBED))?;
    Ok((sub, dir))
}

/// The billing period as we know it without asking Polar: it ends at `paid_until`.
fn known_period(sub: &SubRow) -> Window {
    let b = Billing::parse(&sub.billing).unwrap_or(Billing::Month);
    Window {
        start: add_months(sub.paid_until, -months(b)),
        end: sub.paid_until,
    }
}

fn credit_month(sub: &SubRow) -> Window {
    Window {
        start: sub.period_start,
        end: sub.period_end,
    }
}

fn quote_for(sub: &SubRow, to: &ChangeInput, period: Window, at: i64) -> ApiResult<UpgradeQuote> {
    let from_billing = Billing::parse(&sub.billing).unwrap_or(Billing::Month);
    upgrade_quote(
        Pricing::get(),
        (&sub.plan_id, from_billing),
        (&to.plan_id, to.billing),
        period,
        credit_month(sub),
        at,
    )
    .ok_or_else(|| ApiError::internal("no upgrade quote"))
}

fn quote_json(
    sub: &SubRow,
    input: &ChangeInput,
    dir: Direction,
    period: Window,
    now: i64,
) -> ApiResult<Value> {
    let base = json!({
        "direction": dir.as_str(), "plan_id": input.plan_id, "billing": input.billing.as_str(),
        "from": { "plan_id": sub.plan_id, "billing": sub.billing },
        // A change resumes a plan that was set to end.
        "resumes_plan": sub.cancel_at_period_end != 0,
    });
    let mut v = base;
    match dir {
        Direction::Upgrade => {
            let q = quote_for(sub, input, period, now)?;
            let end = if q.resets_period {
                add_months(now, months(input.billing))
            } else {
                period.end
            };
            v["applies_at"] = json!(rfc3339(now));
            v["charge_usd_cents"] = json!(q.charge_cents);
            v["extra_credits"] = json!(credits_str(q.extra_credits));
            v["new_period"] = json!(q.resets_period);
            v["period_end"] = json!(rfc3339(end));
        }
        Direction::Downgrade => {
            v["applies_at"] = json!(rfc3339(period.end));
            v["charge_usd_cents"] = json!(0);
            v["extra_credits"] = json!(credits_str(0));
            v["new_period"] = json!(true);
            v["period_end"] = json!(rfc3339(period.end));
        }
    }
    Ok(v)
}

/// `GET /v1/billing/plan-change/quote`.
pub async fn quote(env: &Env, account: &str, input: &ChangeInput) -> ApiResult<Value> {
    let db = push::db(env)?;
    let (sub, dir) = context(&db, account, input).await?;
    quote_json(&sub, input, dir, known_period(&sub), edge::now_ms())
}

fn product(env: &Env, sub: &SubRow, plan: &str, billing: Billing) -> ApiResult<Option<String>> {
    if sub.provider.as_deref() == Some(provider::DEV) {
        return Ok(None);
    }
    provider::expected_product(env, "subscription", plan, billing.as_str())
        .map(Some)
        .ok_or_else(|| {
            ApiError::new(
                &snapfzz_billing_core::errors::CHECKOUT_UNAVAILABLE,
                format!("No Polar product is set for {} {}.", plan, billing.as_str()),
            )
        })
}

/// Polar's current billing period, read from the subscription object.
fn polar_period(v: &Value) -> Option<Window> {
    let t = |k: &str| v.get(k).and_then(Value::as_str).and_then(polar::time_ms);
    Some(Window {
        start: t("current_period_start")?,
        end: t("current_period_end")?,
    })
}

fn new_row(
    sub: &SubRow,
    input: &ChangeInput,
    dir: Direction,
    period: Window,
    now: i64,
) -> ApiResult<ChangeRow> {
    Ok(ChangeRow {
        id: fulfil::new_id("pc")?,
        account_id: sub.account_id.clone(),
        kind: dir.as_str().into(),
        status: "requested".into(),
        from_plan: sub.plan_id.clone(),
        from_billing: sub.billing.clone(),
        to_plan: input.plan_id.clone(),
        to_billing: input.billing.as_str().into(),
        provider: sub
            .provider
            .clone()
            .unwrap_or_else(|| provider::POLAR.into()),
        provider_sub: sub.provider_ref.clone(),
        period_start: period.start,
        period_end: period.end,
        credit_start: sub.period_start,
        credit_end: sub.period_end,
        applies_at: None,
        quoted_cents: None,
        quoted_credits: None,
        order_id: None,
        created_at: now,
        updated_at: now,
    })
}

/// `POST /v1/billing/plan-change`.
pub async fn change(env: &Env, account: &str, input: &ChangeInput) -> ApiResult<Value> {
    let db = push::db(env)?;
    let (sub, dir) = context(&db, account, input).await?;
    let now = edge::now_ms();
    let is_dev = sub.provider.as_deref() == Some(provider::DEV);
    let sub_ref = sub.provider_ref.clone().unwrap_or_default();
    let to_product = product(env, &sub, &input.plan_id, input.billing)?;
    // Polar's own period is the one it prorates over; dev uses ours.
    let period = if is_dev {
        known_period(&sub)
    } else {
        let remote = provider::polar_subscription(env, &sub_ref).await?;
        // Polar does not update a subscription that is set to cancel: resume it first.
        if remote.get("cancel_at_period_end").and_then(Value::as_bool) == Some(true) {
            provider::polar_update(env, &sub_ref, json!({ "cancel_at_period_end": false })).await?;
        }
        polar_period(&remote).unwrap_or_else(|| known_period(&sub))
    };
    if sub.cancel_at_period_end != 0 {
        store::set_cancel_at_period_end(&db, account, 0, now).await?;
    }
    let mut row = new_row(&sub, input, dir, period, now)?;
    let result = match dir {
        Direction::Upgrade => upgrade(env, &db, &sub, input, &mut row, to_product.as_deref()).await,
        Direction::Downgrade => downgrade(env, &db, &sub, &mut row, to_product.as_deref()).await,
    };
    if let Err(e) = result {
        if sub.cancel_at_period_end != 0 {
            // Put the cancellation back as it was.
            if !is_dev {
                let _ = provider::polar_cancel(env, &sub_ref).await;
            }
            store::set_cancel_at_period_end(&db, account, 1, edge::now_ms()).await?;
        }
        return Err(e);
    }
    push::push_settings(env, account).await?;
    let mut out = state::billing_state(env, account).await?;
    out["plan_change"] = json!({ "id": row.id, "direction": dir.as_str(), "status": row.status,
        "charge_usd_cents": row.quoted_cents, "extra_credits": row.quoted_credits.map(credits_str),
        "applies_at": row.applies_at.map(rfc3339) });
    Ok(out)
}

async fn upgrade(
    env: &Env,
    db: &D1Database,
    sub: &SubRow,
    input: &ChangeInput,
    row: &mut ChangeRow,
    to_product: Option<&str>,
) -> ApiResult<()> {
    let now = row.created_at;
    let q = quote_for(
        sub,
        input,
        Window {
            start: row.period_start,
            end: row.period_end,
        },
        now,
    )?;
    row.quoted_cents = Some(q.charge_cents);
    row.quoted_credits = Some(q.extra_credits);
    row.applies_at = Some(now);
    // Written first, so the webhook that confirms the payment always finds it.
    changes::insert(db, row).await?;
    // A new update replaces a scheduled one, at Polar and here.
    changes::close_scheduled(db, &sub.account_id, "canceled", now).await?;
    let sub_ref = sub.provider_ref.clone().unwrap_or_default();
    let applied = match to_product {
        Some(prod) => provider::polar_update(
            env,
            &sub_ref,
            json!({ "product_id": prod, "proration_behavior": "invoice" }),
        )
        .await
        .map(|_| ()),
        None => Ok(()),
    };
    if let Err(e) = applied {
        changes::set_status(db, &row.id, "requested", "failed", edge::now_ms()).await?;
        return Err(e);
    }
    // Polar applied it (the payment went through): the plan's perks switch now.
    store::set_plan(
        db,
        &sub.account_id,
        &input.plan_id,
        input.billing.as_str(),
        edge::now_ms(),
    )
    .await?;
    if to_product.is_none() {
        // The dev provider: the same webhook Polar sends for the prorated order.
        let body = json!({
            "type": "order.paid",
            "data": { "id": format!("dev_pu_{}", row.id), "billing_reason": "subscription_update",
                "net_amount": q.charge_cents, "total_amount": q.charge_cents, "tax_amount": 0, "currency": "usd",
                "created_at": rfc3339(now), "subscription_id": sub_ref,
                "metadata": { "account_id": sub.account_id }, "customer": { "external_id": sub.account_id } }
        });
        dev::deliver(env, &format!("dev_evt_pu_{}", row.id), &body).await?;
    }
    if let Some(r) = changes::by_id(db, &row.id).await? {
        row.status = r.status;
    }
    Ok(())
}

async fn downgrade(
    env: &Env,
    db: &D1Database,
    sub: &SubRow,
    row: &mut ChangeRow,
    to_product: Option<&str>,
) -> ApiResult<()> {
    let now = row.created_at;
    let mut applies_at = row.period_end;
    if let Some(prod) = to_product {
        let sub_ref = sub.provider_ref.clone().unwrap_or_default();
        let v = provider::polar_update(
            env,
            &sub_ref,
            json!({ "product_id": prod, "proration_behavior": "next_period" }),
        )
        .await?;
        if let Some(p) = polar::subscription_pending(&v) {
            applies_at = p.applies_at;
        }
    }
    changes::close_scheduled(db, &sub.account_id, "canceled", now).await?;
    row.status = "scheduled".into();
    row.applies_at = Some(applies_at);
    changes::insert(db, row).await
}

/// `DELETE /v1/billing/plan-change`: drop the scheduled downgrade.
pub async fn cancel_scheduled(env: &Env, account: &str) -> ApiResult<Value> {
    let db = push::db(env)?;
    let row = changes::latest(&db, account, "scheduled")
        .await?
        .ok_or_else(|| ApiError::of(&NO_SCHEDULED_CHANGE))?;
    if row.provider == provider::POLAR
        && let Some(r) = &row.provider_sub
    {
        provider::polar_update(env, r, json!({ "pending_update": null })).await?;
    }
    changes::close_scheduled(&db, account, "canceled", edge::now_ms()).await?;
    state::billing_state(env, account).await
}

/// `scheduled_change` of `GET /v1/billing`.
pub async fn scheduled_json(db: &D1Database, account: &str) -> ApiResult<Value> {
    Ok(match changes::latest(db, account, "scheduled").await? {
        Some(r) => {
            json!({ "plan_id": r.to_plan, "billing": r.to_billing, "from": r.applies_at.map(rfc3339) })
        }
        None => Value::Null,
    })
}

/// The scheduled change a cycle on `target` carries out, for the dev provider
/// (its cycle has no product) and to close the row afterwards.
pub async fn scheduled(db: &D1Database, account: &str) -> ApiResult<Option<ChangeRow>> {
    changes::latest(db, account, "scheduled").await
}

/// Mark the scheduled change for `plan`/`billing` as applied by a cycle.
pub async fn applied_by_cycle(
    db: &D1Database,
    account: &str,
    plan: &str,
    billing: &str,
) -> ApiResult<()> {
    if let Some(r) = scheduled(db, account).await?
        && r.to_plan == plan
        && r.to_billing == billing
    {
        changes::set_status(db, &r.id, "scheduled", "applied", edge::now_ms()).await?;
    }
    Ok(())
}

/// `subscription.updated`: keep the scheduled change in step with Polar's
/// `pending_update` (it can be dropped or set in Polar's customer portal).
pub async fn subscription_updated(env: &Env, u: SubscriptionUpdate) -> ApiResult<Value> {
    let db = push::db(env)?;
    let Some(sub) = store::subscription_by_provider(&db, &u.subscription).await? else {
        return Ok(json!({ "ignored": "unknown subscription" }));
    };
    let acc = sub.account_id.as_str();
    let now = edge::now_ms();
    let current = scheduled(&db, acc).await?;
    let target = u
        .pending
        .as_ref()
        .and_then(|p| p.product_id.as_deref())
        .and_then(|prod| provider::product_plan(env, prod));
    match (current, &u.pending, target) {
        (Some(r), None, _) => {
            // Applied (the subscription is on the new product) or dropped.
            let on_target = u
                .product_id
                .as_deref()
                .and_then(|p| provider::product_plan(env, p))
                == Billing::parse(&r.to_billing).map(|b| (r.to_plan.clone(), b));
            let to = if on_target { "applied" } else { "canceled" };
            changes::set_status(&db, &r.id, "scheduled", to, now).await?;
            Ok(json!({ "scheduled_change": to }))
        }
        (Some(r), Some(p), Some((plan, b))) if r.to_plan == plan && r.to_billing == b.as_str() => {
            if r.applies_at != Some(p.applies_at) {
                changes::set_applies_at(&db, &r.id, p.applies_at, now).await?;
            }
            Ok(json!({ "scheduled_change": "kept" }))
        }
        (_, Some(p), Some((plan, b))) => {
            // Set somewhere else (Polar's portal): record it so the account shows it.
            let input = ChangeInput {
                plan_id: plan,
                billing: b,
            };
            let period = known_period(&sub);
            let dir = direction(
                Pricing::get(),
                (
                    &sub.plan_id,
                    Billing::parse(&sub.billing).unwrap_or(Billing::Month),
                ),
                (&input.plan_id, input.billing),
            )
            .unwrap_or(Direction::Downgrade);
            let mut row = new_row(&sub, &input, dir, period, now)?;
            row.status = "scheduled".into();
            row.applies_at = Some(p.applies_at);
            changes::close_scheduled(&db, acc, "canceled", now).await?;
            changes::insert(&db, &row).await?;
            Ok(json!({ "scheduled_change": "recorded" }))
        }
        _ => Ok(json!({ "ignored": "no scheduled change" })),
    }
}

/// An `order.paid` with `billing_reason: subscription_update`: the prorated
/// charge of an upgrade. It grants the extra credits once, when the amount is
/// the one we quote for the moment Polar made the order.
pub async fn update_paid(env: &Env, event_id: &str, o: PaidOrder) -> ApiResult<Value> {
    let db = push::db(env)?;
    let Some(sub_ref) = o.subscription.clone() else {
        return Ok(json!({ "ignored": "update without a subscription" }));
    };
    let Some(sub) = store::subscription_by_provider(&db, &sub_ref).await? else {
        return Ok(json!({ "ignored": "unknown subscription" }));
    };
    let order_id = format!("ord_{}", fulfil::hex_id(&o.provider_order));
    if store::order(&db, &order_id)
        .await?
        .is_some_and(|x| x.status == "paid")
    {
        return Ok(json!({ "duplicate": true, "order_id": order_id }));
    }
    let acc = sub.account_id.clone();
    if o.account_id.as_deref().is_some_and(|a| a != acc) {
        return refuse(env, event_id, &o, None, "account_id").await;
    }
    let is_dev = sub.provider.as_deref() == Some(provider::DEV);
    if is_dev && !provider::dev_enabled(env) {
        return refuse(env, event_id, &o, None, "provider").await;
    }
    // The upgrade this order pays: the newest one still waiting, for this product.
    let Some(change) = changes::latest(&db, &acc, "requested").await? else {
        edge::log(
            "billing",
            "plan_change_unknown",
            json!({ "account_id": acc, "provider_order": o.provider_order }),
        );
        return Ok(json!({ "ignored": "no plan change is waiting" }));
    };
    let to_billing = Billing::parse(&change.to_billing).unwrap_or(Billing::Month);
    if !is_dev {
        let want =
            provider::expected_product(env, "subscription", &change.to_plan, to_billing.as_str());
        if want.is_none() || o.product_id != want {
            return refuse(env, event_id, &o, Some(&change), "product").await;
        }
    }
    if o.currency.as_deref() != Some("usd") {
        return refuse(env, event_id, &o, Some(&change), "currency").await;
    }
    let from_billing = Billing::parse(&change.from_billing).unwrap_or(Billing::Month);
    let at = o.created_ms.unwrap_or_else(edge::now_ms);
    let q = upgrade_quote(
        Pricing::get(),
        (&change.from_plan, from_billing),
        (&change.to_plan, to_billing),
        Window {
            start: change.period_start,
            end: change.period_end,
        },
        Window {
            start: change.credit_start,
            end: change.credit_end,
        },
        at,
    )
    .ok_or_else(|| ApiError::internal("plan change is not an upgrade"))?;
    let paid = o.net_cents.unwrap_or(-1);
    if !q.matches(paid) {
        edge::log(
            "billing",
            "plan_change_amount_mismatch",
            json!({ "account_id": acc, "change_id": change.id, "provider_order": o.provider_order,
                "expected_cents": q.charge_cents, "paid_cents": o.net_cents, "tolerance_cents": q.lines,
                "event_id": event_id }),
        );
        changes::set_status(&db, &change.id, "requested", "mismatch", edge::now_ms()).await?;
        store::record_event(&db, "polar", event_id, "payment_mismatch", edge::now_ms()).await?;
        return Ok(json!({ "payment_mismatch": "amount", "granted": false }));
    }
    let p = Pricing::get();
    let credits = if q.resets_period {
        p.plan(&change.to_plan).map_or(0, |x| x.credits_month.mc())
    } else {
        q.extra_credits
    };
    let now = edge::now_ms();
    let order = OrderRow {
        id: order_id.clone(),
        account_id: acc.clone(),
        kind: "subscription".into(),
        status: "pending".into(),
        plan_id: Some(change.to_plan.clone()),
        billing: Some(change.to_billing.clone()),
        credits: Some(credits),
        list_usd_cents: paid,
        discount_usd_cents: 0,
        total_usd_cents: paid,
        promotion_id: None,
        promotion_months: None,
        next_invoice_discount_usd_cents: 0,
        provider: sub
            .provider
            .clone()
            .unwrap_or_else(|| provider::POLAR.into()),
        provider_ref: Some(o.provider_order.clone()),
        // A same-period upgrade only adds credits; monthly to yearly starts a
        // new period like a renewal, and a refund of it ends the plan.
        source: if q.resets_period {
            "plan_change_period"
        } else {
            "plan_change"
        }
        .into(),
        created_at: now,
        updated_at: now,
        paid_at: None,
    };
    if store::order(&db, &order.id).await?.is_none() {
        store::insert_order(&db, &order).await?;
    }
    changes::set_order(&db, &change.id, &order.id, now).await?;
    let result = if q.resets_period {
        // Monthly to yearly: Polar started a new yearly period now; so does the account.
        fulfil::fulfil_order(env, order.clone(), Some(sub_ref)).await
    } else {
        prorated(env, &db, &order, &change, now).await
    };
    let out = result?;
    changes::set_status(&db, &change.id, "requested", "applied", edge::now_ms()).await?;
    changes::map_provider_order(&db, &o.provider_order, &order.id, &acc, edge::now_ms()).await?;
    Ok(
        json!({ "order_id": order.id, "plan_change": change.id, "extra_credits": credits_str(credits), "result": out }),
    )
}

/// Grant the extra credits of a same-period upgrade. The period end stays.
async fn prorated(
    env: &Env,
    db: &D1Database,
    order: &OrderRow,
    change: &ChangeRow,
    now: i64,
) -> ApiResult<Value> {
    if !store::claim_order(db, &order.id, now).await? {
        return Ok(json!({ "duplicate": true, "order_id": order.id }));
    }
    let run = async {
        store::set_plan(
            db,
            &order.account_id,
            &change.to_plan,
            &change.to_billing,
            now,
        )
        .await?;
        push::push_settings(env, &order.account_id).await?;
        let credits = order.credits.unwrap_or(0);
        if credits > 0 {
            push::grant(
                env,
                &order.account_id,
                credits,
                "monthly",
                "grant",
                &format!("order:{}", order.id),
                None,
                None,
            )
            .await?;
        }
        store::insert_invoice(
            db,
            &format!("inv_{}", order.id),
            &order.account_id,
            Some(&order.id),
            "plan_change",
            order.total_usd_cents,
            0,
            0,
            "paid",
            Some((now, change.period_end)),
            now,
        )
        .await
    };
    if let Err(e) = run.await {
        store::reopen_order(db, &order.id, edge::now_ms()).await?;
        return Err(e);
    }
    crate::odoo::order_paid(env, order).await;
    Ok(json!({ "order_id": order.id, "status": "paid" }))
}

async fn refuse(
    env: &Env,
    event_id: &str,
    o: &PaidOrder,
    change: Option<&ChangeRow>,
    why: &str,
) -> ApiResult<Value> {
    let db = push::db(env)?;
    edge::log(
        "billing",
        "payment_mismatch",
        json!({ "reason": why, "change_id": change.map(|c| c.id.clone()), "provider_order": o.provider_order,
            "event_id": event_id, "paid_net_cents": o.net_cents, "currency": o.currency }),
    );
    if let Some(c) = change {
        changes::set_status(&db, &c.id, "requested", "mismatch", edge::now_ms()).await?;
    }
    store::record_event(&db, "polar", event_id, "payment_mismatch", edge::now_ms()).await?;
    Ok(json!({ "payment_mismatch": why, "granted": false }))
}
