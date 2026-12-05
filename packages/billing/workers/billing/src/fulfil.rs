//! What a payment does: grant credits, start or renew a subscription, reset
//! benefits and draws. Every step is idempotent on a ref, so a webhook that is
//! retried after a failure finishes the job without doing anything twice.

use crate::store::{self, OrderRow, SubRow};
use crate::{odoo, provider, push};
use serde_json::{Value, json};
use snapfzz_billing_core::entitlements::{build_settings, in_force};
use snapfzz_billing_core::period::{Cause, Renewal, paid_until, renewal};
use snapfzz_billing_core::quote::{Billing, overage_cents};
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::{ApiError, ApiResult, ids};
use snapfzz_shared_edge as edge;
use worker::{D1Database, Env};

/// Claim a paid order and apply it. Returns false when it was already applied.
pub async fn fulfil_order(env: &Env, order: OrderRow, sub_ref: Option<String>) -> ApiResult<Value> {
    let db = push::db(env)?;
    let now = edge::now_ms();
    if !store::claim_order(&db, &order.id, now).await? {
        return Ok(json!({ "duplicate": true, "order_id": order.id }));
    }
    let result = match order.kind.as_str() {
        "topup" => topup(env, &order, now).await,
        _ => subscribe(env, &db, &order, sub_ref, now).await,
    };
    if let Err(e) = result {
        edge::log(
            "billing",
            "fulfil_failed",
            json!({ "order_id": order.id, "error": e.message }),
        );
        store::reopen_order(&db, &order.id, edge::now_ms()).await?;
        return Err(e);
    }
    odoo::order_paid(env, &order).await;
    Ok(json!({ "order_id": order.id, "status": "paid" }))
}

async fn topup(env: &Env, order: &OrderRow, now: i64) -> ApiResult<()> {
    let db = push::db(env)?;
    let credits = order.credits.unwrap_or(0);
    push::grant(
        env,
        &order.account_id,
        credits,
        "prepaid",
        "topup",
        &format!("order:{}", order.id),
        None,
        None,
    )
    .await?;
    store::insert_invoice(
        &db,
        &format!("inv_{}", order.id),
        &order.account_id,
        Some(&order.id),
        "topup",
        order.total_usd_cents,
        0,
        0,
        0,
        "paid",
        None,
        now,
    )
    .await
}

async fn subscribe(
    env: &Env,
    db: &D1Database,
    o: &OrderRow,
    sub_ref: Option<String>,
    now: i64,
) -> ApiResult<()> {
    let p = Pricing::get();
    let acc = o.account_id.as_str();
    let plan_id = o.plan_id.clone().unwrap_or_default();
    let billing = o
        .billing
        .as_deref()
        .and_then(Billing::parse)
        .ok_or_else(|| ApiError::internal("subscription order without a billing period"))?;
    let existing = store::subscription(db, acc).await?;
    let cause = match &existing {
        None => Cause::Subscribe,
        Some(s) if s.plan_id == plan_id && s.billing == billing.as_str() => Cause::Renew,
        Some(_) => Cause::ChangePlan,
    };
    let ben = store::benefit_state(db, acc).await?;
    let trials = store::trials(db, acc, now).await?;
    let view = existing.as_ref().map(SubRow::view);
    let before = build_settings(p, now, view.as_ref(), &ben.selected, &trials, &[]);
    let active: Vec<String> = before.benefits.iter().map(|b| b.id.clone()).collect();
    let r = renewal(
        p,
        &plan_id,
        billing,
        cause,
        now,
        existing.as_ref().map(|s| s.period_end),
        &active,
    )
    .ok_or_else(|| ApiError::internal("unknown plan on order"))?;

    // The won next-invoice discount: used when applied at quote time, or
    // owed back when the provider charged full price.
    let mut bps = existing.as_ref().map_or(0, |s| s.next_invoice_discount_bps);
    let mut refund_due = 0;
    if o.next_invoice_discount_usd_cents > 0 {
        bps = 0;
    } else if bps > 0
        && o.total_usd_cents > 0
        && store::once(db, &format!("discount:{}", o.id), now).await?
    {
        refund_due = (o.total_usd_cents * bps.min(10_000) + 5_000) / 10_000;
        bps = 0;
    }
    let keep_upgrade = existing
        .as_ref()
        .and_then(|s| s.upgrade_plan_id.clone().zip(s.upgrade_until))
        .filter(|(_, u)| *u > now);
    let sub = SubRow {
        account_id: acc.to_string(),
        plan_id: plan_id.clone(),
        billing: billing.as_str().into(),
        status: "active".into(),
        period_start: r.period_start,
        period_end: r.period_end,
        paid_until: paid_until(r.period_start, billing),
        cancel_at_period_end: 0,
        cap_credits: existing.as_ref().map_or(Some(0), |s| s.cap_credits),
        provider: Some(o.provider.clone()),
        provider_ref: sub_ref.or_else(|| existing.as_ref().and_then(|s| s.provider_ref.clone())),
        promotion_id: o.promotion_id.clone(),
        promotion_months_left: o.promotion_months,
        next_invoice_discount_bps: bps,
        upgrade_plan_id: keep_upgrade.as_ref().map(|u| u.0.clone()),
        upgrade_until: keep_upgrade.map(|u| u.1),
        created_at: existing.as_ref().map_or(now, |s| s.created_at),
        updated_at: now,
    };
    store::save_subscription(db, &sub).await?;
    new_period_state(db, acc, &sub, &r, &o.id, now).await?;
    push::push_settings(env, acc).await?;
    let out = grant_period(
        env,
        acc,
        &r,
        &format!("order:{}", o.id),
        if cause == Cause::Subscribe {
            "grant"
        } else {
            "renewal"
        },
    )
    .await?;
    overage_invoice(db, existing.as_ref(), &o.id, out, now).await?;
    let kind = if o.source == "renewal" {
        "renewal"
    } else {
        "subscription"
    };
    store::insert_invoice(
        db,
        &format!("inv_{}", o.id),
        acc,
        Some(&o.id),
        kind,
        o.total_usd_cents,
        o.discount_usd_cents,
        refund_due,
        0,
        "paid",
        Some((r.period_start, r.period_end)),
        now,
    )
    .await
}

/// Draws and benefit slots for a new credit period.
async fn new_period_state(
    db: &D1Database,
    acc: &str,
    sub: &SubRow,
    r: &Renewal,
    key: &str,
    now: i64,
) -> ApiResult<()> {
    let p = Pricing::get();
    if store::once(db, &format!("pulls:{key}"), now).await? {
        let (mut st, _) = store::draw_state(db, acc).await?;
        st.new_period(r.pulls);
        store::set_draw_state(db, acc, &st, now).await?;
    }
    let mut ben = store::benefit_state(db, acc).await?;
    ben.extra_slots = 0;
    // Picks carry over; drop what the new plan does not allow.
    let rank = p.plan_rank(&sub.plan_id).unwrap_or(0);
    ben.selected.retain(|id| {
        p.benefit(id).is_some_and(|b| {
            b.effect.implemented() && p.plan_rank(&b.min_plan).is_some_and(|x| x <= rank)
        })
    });
    ben.selected.truncate(r.slots.max(0) as usize);
    store::save_benefit_state(db, acc, &ben, now).await
}

async fn grant_period(
    env: &Env,
    acc: &str,
    r: &Renewal,
    ref_: &str,
    reason: &str,
) -> ApiResult<Value> {
    push::grant(
        env,
        acc,
        r.credits,
        "monthly",
        reason,
        ref_,
        None,
        Some(json!({ "period_start": r.period_start, "period_end": r.period_end, "carry_until": r.carry_until })),
    )
    .await
}

/// Overage used in the period that just closed becomes a due invoice.
async fn overage_invoice(
    db: &D1Database,
    old: Option<&SubRow>,
    key: &str,
    grant: Value,
    now: i64,
) -> ApiResult<()> {
    let used = grant
        .get("overage_used")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let (Some(old), true) = (old, used > 0) else {
        return Ok(());
    };
    let usd_per_thousand = Pricing::get()
        .plan(&old.plan_id)
        .map_or(0, |p| p.overage_usd_per_thousand_credits);
    let amount = overage_cents(used, usd_per_thousand);
    store::insert_invoice(
        db,
        &format!("inv_over_{key}"),
        &old.account_id,
        None,
        "overage",
        amount,
        0,
        0,
        used,
        "due",
        Some((old.period_start, old.period_end)),
        now,
    )
    .await?;
    store::ledger(
        db,
        &old.account_id,
        "live",
        0,
        None,
        "overage",
        &format!("overage:{key}"),
        now,
    )
    .await?;
    Ok(())
}

/// A payment the provider took for the next period of an existing subscription.
pub async fn renewal_paid(
    env: &Env,
    sub: &SubRow,
    provider_order: &str,
    amount: i64,
) -> ApiResult<Value> {
    let db = push::db(env)?;
    let now = edge::now_ms();
    let id = format!("ord_{}", hex_id(provider_order));
    let order = OrderRow {
        id,
        account_id: sub.account_id.clone(),
        kind: "subscription".into(),
        status: "pending".into(),
        plan_id: Some(sub.plan_id.clone()),
        billing: Some(sub.billing.clone()),
        credits: Pricing::get()
            .plan(&sub.plan_id)
            .map(|p| p.credits_month.mc()),
        list_usd_cents: amount,
        discount_usd_cents: 0,
        total_usd_cents: amount,
        promotion_id: None,
        promotion_months: None,
        next_invoice_discount_usd_cents: 0,
        provider: sub
            .provider
            .clone()
            .unwrap_or_else(|| provider::POLAR.into()),
        provider_ref: Some(provider_order.to_string()),
        source: "renewal".into(),
        created_at: now,
        updated_at: now,
        paid_at: None,
    };
    // A redelivery finds the order and goes through the claim, which says duplicate.
    if store::order(&db, &order.id).await?.is_none() {
        store::insert_order(&db, &order).await?;
    }
    fulfil_order(env, order, sub.provider_ref.clone()).await
}

pub fn hex_id(s: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(&Sha256::digest(s.as_bytes())[..10])
}

/// Move a yearly subscription into its next month, or stop credits for a
/// subscription that is no longer in force. Run by the scheduled job.
pub async fn run_period(env: &Env, sub: &SubRow, now: i64) -> ApiResult<bool> {
    let db = push::db(env)?;
    let p = Pricing::get();
    let view = sub.view();
    let acc = sub.account_id.as_str();
    if !in_force(&view, now) {
        // Marked done only after the work, so a failed run is tried again. Every
        // step is idempotent on the key.
        let key = format!("lapse:{acc}:{}", sub.period_end);
        if store::seen_event(&db, &key).await? {
            return Ok(false);
        }
        let r = Renewal {
            period_start: now,
            period_end: now,
            credits: 0,
            carry_until: None,
            pulls: 0,
            slots: 0,
        };
        // The period is closing: what was used on overage is billed, not forgiven.
        let out = grant_period(env, acc, &r, &key, "expiry").await?;
        overage_invoice(&db, Some(sub), &key, out, now).await?;
        push::push_settings(env, acc).await?;
        store::record_event(&db, "internal", &key, "once", now).await?;
        return Ok(true);
    }
    let billing = Billing::parse(&sub.billing).unwrap_or(Billing::Month);
    if billing != Billing::Year || sub.status != "active" || sub.period_end >= sub.paid_until {
        return Ok(false);
    }
    let ben = store::benefit_state(&db, acc).await?;
    let trials = store::trials(&db, acc, now).await?;
    let before = build_settings(p, now, Some(&view), &ben.selected, &trials, &[]);
    let active: Vec<String> = before.benefits.iter().map(|b| b.id.clone()).collect();
    let r = renewal(
        p,
        &sub.plan_id,
        billing,
        Cause::YearlyMonth,
        now,
        Some(sub.period_end),
        &active,
    )
    .ok_or_else(|| ApiError::internal("unknown plan on subscription"))?;
    let changed = edge::d1::run(
        &db,
        "UPDATE subscription SET period_start = ?3, period_end = ?4, updated_at = ?5 WHERE account_id = ?1 AND period_end = ?2",
        &[acc.into(), sub.period_end.into(), r.period_start.into(), r.period_end.into(), now.into()],
    )
    .await?;
    if changed != 1 {
        return Ok(false);
    }
    let key = format!("period:{acc}:{}", sub.period_end);
    let mut next = sub.clone();
    next.period_start = r.period_start;
    next.period_end = r.period_end;
    new_period_state(&db, acc, &next, &r, &key, now).await?;
    push::push_settings(env, acc).await?;
    let out = grant_period(env, acc, &r, &key, "renewal").await?;
    overage_invoice(&db, Some(sub), &key, out, now).await?;
    Ok(true)
}

/// A random id with a prefix, for rows billing creates itself.
pub fn new_id(prefix: &str) -> ApiResult<String> {
    Ok(ids::id(prefix, &edge::random::<12>()?))
}
