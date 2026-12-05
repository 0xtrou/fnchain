//! `BillingState` and the signed-in settings that change it: cap, cancel and
//! benefit picks.

use crate::{draws, odoo, provider, push, store};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::entitlements::{effective_plan_id, in_force};
use snapfzz_billing_core::errors::{BENEFIT_CHANGE_USED, INVALID_CAP};
use snapfzz_billing_core::quote::Billing;
use snapfzz_billing_core::selection::{slots, validate};
use snapfzz_shared_core::credits::Credits;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::time::rfc3339;
use snapfzz_shared_core::{ApiError, ApiResult, codes};
use snapfzz_shared_edge as edge;
use worker::{Env, Request};

pub async fn billing_state(env: &Env, account: &str) -> ApiResult<Value> {
    let db = push::db(env)?;
    let now = edge::now_ms();
    let p = Pricing::get();
    // Finish any draw whose rewards did not land the first time.
    draws::apply_pending(env, account).await?;
    let sub = store::subscription(&db, account).await?;
    let live = push::live_state(env, account).await?;
    let test = push::test_state(env, account).await?;
    let ben = store::benefit_state(&db, account).await?;
    let trials = store::trials(&db, account, now).await?;
    let view = sub
        .as_ref()
        .map(store::SubRow::view)
        .filter(|v| in_force(v, now));
    let slot_count = view.as_ref().map_or(0, |v| {
        slots(
            p,
            &v.plan_id,
            Billing::parse(&v.billing).unwrap_or(Billing::Month),
            ben.extra_slots,
        )
    });
    let can_change = view
        .as_ref()
        .is_some_and(|v| ben.changed_period != Some(v.period_start));
    let (draw, _) = store::draw_state(&db, account).await?;
    let guarantee = view
        .as_ref()
        .and_then(|v| p.plan(&v.plan_id))
        .and_then(|pl| pl.gacha_monthly_guarantee.clone());
    Ok(json!({
        "subscription": sub.as_ref().filter(|s| in_force(&s.view(), now) || s.status != "canceled").map(store::SubRow::json),
        "balance": live.balance(),
        "test_balance": test.balance(),
        "benefits": {
            "slots": slot_count, "selected": ben.selected,
            "trials": trials.iter().map(|t| json!({ "benefit": t.benefit, "until": rfc3339(t.until) })).collect::<Vec<_>>(),
            "can_change": can_change,
        },
        "draws": {
            "pulls_available": if view.is_some() { draw.available() } else { 0 },
            "pity": draw.pity,
            "legendary_hard_pity": p.gacha.pity.legendary_hard_pity,
            "guarantee": guarantee,
        },
        "free_calls": live.free_calls_json(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapInput {
    /// Whole credits; stored as millicredits.
    cap_credits: Option<Credits>,
}

/// `PUT /v1/billing/cap`.
pub async fn set_cap(req: &mut Request, env: &Env, account: &str) -> ApiResult<Value> {
    let input: CapInput = edge::read_small_json(req).await?;
    if input
        .cap_credits
        .is_some_and(|c| c.mc() < 0 || !c.is_whole())
    {
        return Err(ApiError::of(&INVALID_CAP).with_field("cap_credits"));
    }
    let db = push::db(env)?;
    let mut s = store::subscription(&db, account)
        .await?
        .ok_or_else(|| ApiError::of(&codes::NO_SUBSCRIPTION))?;
    s.cap_credits = input.cap_credits.map(Credits::mc);
    s.updated_at = edge::now_ms();
    store::save_subscription(&db, &s).await?;
    push::push_settings(env, account).await?;
    billing_state(env, account).await
}

/// `POST /v1/billing/cancel`: the plan runs to the end of the paid period.
pub async fn cancel(env: &Env, account: &str) -> ApiResult<Value> {
    let db = push::db(env)?;
    let mut s = store::subscription(&db, account)
        .await?
        .ok_or_else(|| ApiError::of(&codes::NO_SUBSCRIPTION))?;
    if s.provider.as_deref() == Some(provider::POLAR)
        && let Some(r) = &s.provider_ref
    {
        provider::polar_cancel(env, r).await?;
    }
    s.cancel_at_period_end = 1;
    s.updated_at = edge::now_ms();
    store::save_subscription(&db, &s).await?;
    push::push_settings(env, account).await?;
    if s.provider.as_deref() == Some(provider::DEV) {
        odoo::subscription_canceled(env, account).await;
    }
    billing_state(env, account).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BenefitsInput {
    selected: Vec<String>,
}

/// `PUT /v1/benefits`. Picks change once per period; the first pick is free.
pub async fn set_benefits(req: &mut Request, env: &Env, account: &str) -> ApiResult<Value> {
    let input: BenefitsInput = edge::read_small_json(req).await?;
    let db = push::db(env)?;
    let now = edge::now_ms();
    let p = Pricing::get();
    let sub = store::subscription(&db, account).await?;
    let view = sub
        .as_ref()
        .map(store::SubRow::view)
        .filter(|v| in_force(v, now))
        .ok_or_else(|| ApiError::of(&codes::NO_SUBSCRIPTION))?;
    let mut ben = store::benefit_state(&db, account).await?;
    let plan = effective_plan_id(p, &view, now).to_string();
    let billing = Billing::parse(&view.billing).unwrap_or(Billing::Month);
    let n = slots(p, &view.plan_id, billing, ben.extra_slots);
    let picked = validate(p, &plan, n, &input.selected)?;
    let same = {
        let (mut a, mut b) = (picked.clone(), ben.selected.clone());
        a.sort();
        b.sort();
        a == b
    };
    if !same {
        if !ben.selected.is_empty() {
            if ben.changed_period == Some(view.period_start) {
                return Err(ApiError::of(&BENEFIT_CHANGE_USED));
            }
            ben.changed_period = Some(view.period_start);
        }
        ben.selected = picked;
        store::save_benefit_state(&db, account, &ben, now).await?;
        push::push_settings(env, account).await?;
    }
    billing_state(env, account).await
}
