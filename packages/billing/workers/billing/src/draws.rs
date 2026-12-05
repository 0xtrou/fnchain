//! Draws: pull, history, and applying rewards (FR-GA-1 to FR-GA-6). The roll
//! is server-side with the Worker's CSPRNG; the client only animates it.

use crate::push;
use crate::store::{self, DrawRecord, DrawRow, SubRow};
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::entitlements::in_force;
use snapfzz_billing_core::gacha::pull;
use snapfzz_billing_core::rewards::{Award, RewardCtx, awards};
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::time::rfc3339;
use snapfzz_shared_core::{ApiError, ApiResult, codes, ids};
use snapfzz_shared_edge as edge;
use worker::{Env, Request};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PullInput {
    #[serde(default = "one")]
    count: i64,
}

fn one() -> i64 {
    1
}

fn pull_json(r: &DrawRecord) -> Value {
    let name = Pricing::get()
        .reward(&r.reward_id)
        .map_or(r.reward_id.clone(), |x| x.name.clone());
    json!({
        "id": r.id, "created_at": rfc3339(r.created_at), "rarity": r.rarity,
        "reward": { "id": r.reward_id, "name": name },
        "pity_before": r.pity_before, "pity_after": r.pity_after, "guaranteed": r.guaranteed != 0,
    })
}

async fn subscription(env: &Env, account: &str) -> ApiResult<SubRow> {
    let db = push::db(env)?;
    let now = edge::now_ms();
    store::subscription(&db, account)
        .await?
        .filter(|s| in_force(&s.view(), now))
        .ok_or_else(|| ApiError::of(&codes::NO_SUBSCRIPTION))
}

/// `POST /v1/draws/pull`.
pub async fn pull_many(req: &mut Request, env: &Env, account: &str) -> ApiResult<Value> {
    let input: PullInput = edge::read_small_json(req).await?;
    if input.count < 1 {
        return Err(ApiError::invalid("count", "Pull at least one."));
    }
    let p = Pricing::get();
    let db = push::db(env)?;
    let now = edge::now_ms();
    let sub = subscription(env, account).await?;
    apply_pending(env, account).await?;
    let guarantee = p
        .plan(&sub.plan_id)
        .and_then(|pl| pl.gacha_monthly_guarantee.clone());

    let (mut st, version) = store::draw_state(&db, account).await?;
    if st.available() < input.count {
        return Err(ApiError::new(
            &codes::NO_PULLS_LEFT,
            format!(
                "You asked for {} draws and have {}.",
                input.count,
                st.available()
            ),
        ));
    }
    let mut rows = Vec::new();
    for _ in 0..input.count {
        let r = pull(p, &mut st, guarantee.as_deref(), edge::random::<16>()?)?;
        rows.push(DrawRow {
            id: ids::id("pull", &edge::random::<12>()?),
            period_start: Some(sub.period_start),
            rarity: r.rarity,
            reward_id: r.reward_id,
            pity_before: r.pity_before,
            pity_after: r.pity_after,
            guaranteed: r.guaranteed,
        });
    }
    store::ensure_draw_state(&db, account, now).await?;
    if !store::save_draws(&db, account, &st, version, &rows, now).await? {
        return Err(ApiError::new(
            &codes::CONFLICT,
            "Another draw was in progress. Try again.",
        ));
    }
    apply_pending(env, account).await?;
    let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    let all = store::draws(&db, account, 200).await?;
    let mine: Vec<Value> = ids
        .iter()
        .filter_map(|id| all.iter().find(|d| &d.id == id))
        .map(pull_json)
        .collect();
    Ok(json!({
        "pulls": mine,
        "draws": { "pulls_available": st.available(), "pity": st.pity,
            "legendary_hard_pity": p.gacha.pity.legendary_hard_pity, "guarantee": guarantee },
    }))
}

/// `GET /v1/draws/history`.
pub async fn history(env: &Env, account: &str) -> ApiResult<Value> {
    let db = push::db(env)?;
    let rows = store::draws(&db, account, 100).await?;
    Ok(json!({ "pulls": rows.iter().map(pull_json).collect::<Vec<_>>() }))
}

/// Apply the rewards of every draw that has not had them applied. Every step
/// is idempotent on a ref, so this is safe to run again after a failure.
pub async fn apply_pending(env: &Env, account: &str) -> ApiResult<()> {
    let db = push::db(env)?;
    let pending = store::unapplied_draws(&db, account).await?;
    if pending.is_empty() {
        return Ok(());
    }
    let p = Pricing::get();
    let now = edge::now_ms();
    let Some(sub) = store::subscription(&db, account).await? else {
        return Ok(());
    };
    for d in pending {
        let Some(reward) = p.reward(&d.reward_id) else {
            continue;
        };
        let ctx = RewardCtx {
            plan_id: &sub.plan_id,
            period_end: sub.period_end,
            now: d.created_at,
        };
        for (i, award) in awards(p, &reward.effect, &ctx).iter().enumerate() {
            apply(env, account, &d.id, i, award, now).await?;
        }
        push::push_settings(env, account).await?;
        store::mark_draw_applied(&db, &d.id).await?;
    }
    Ok(())
}

async fn apply(
    env: &Env,
    account: &str,
    draw: &str,
    i: usize,
    a: &Award,
    now: i64,
) -> ApiResult<()> {
    let db = push::db(env)?;
    let ref_ = format!("draw:{draw}:{i}");
    match a {
        Award::Credits { amount, expires_at } => {
            push::grant(
                env,
                account,
                *amount,
                "bonus",
                "gacha",
                &ref_,
                *expires_at,
                None,
            )
            .await?;
        }
        Award::Trial { benefit, until } => {
            store::insert_trial(&db, &ref_, account, benefit, *until, now).await?;
        }
        Award::FreeCalls {
            scope,
            calls,
            until,
        } => {
            store::insert_free_grant(&db, &ref_, account, scope, *calls, *until, now).await?;
        }
        Award::Slots { count } => {
            if store::once(&db, &format!("slots:{ref_}"), now).await? {
                let mut b = store::benefit_state(&db, account).await?;
                b.extra_slots += count;
                store::save_benefit_state(&db, account, &b, now).await?;
            }
        }
        Award::DiscountNextInvoice { bps } => {
            if store::once(&db, &format!("discount:{ref_}"), now).await?
                && let Some(mut s) = store::subscription(&db, account).await?
            {
                s.next_invoice_discount_bps = (s.next_invoice_discount_bps + bps).min(10_000);
                s.updated_at = now;
                store::save_subscription(&db, &s).await?;
            }
        }
        Award::PlanUpgrade {
            plan_id,
            until,
            credits,
        } => {
            if store::once(&db, &format!("upgrade:{ref_}"), now).await?
                && let Some(mut s) = store::subscription(&db, account).await?
            {
                s.upgrade_plan_id = Some(plan_id.clone());
                s.upgrade_until = Some(*until);
                s.updated_at = now;
                store::save_subscription(&db, &s).await?;
            }
            if *credits > 0 {
                push::grant(
                    env,
                    account,
                    *credits,
                    "bonus",
                    "gacha",
                    &ref_,
                    Some(*until),
                    None,
                )
                .await?;
            }
        }
    }
    Ok(())
}
