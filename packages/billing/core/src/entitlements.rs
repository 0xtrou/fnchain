//! What an account may do and what a call costs: the settings billing pushes
//! to the AccountDO, and the pricing of one call under benefit effects
//! (FR-CR-9). Every effect goes through `BenefitEffect::implemented()`, so a
//! benefit the server cannot apply is never active.

use serde::{Deserialize, Serialize};
use snapfzz_shared_core::pricing::{BenefitEffect, Pricing};

/// A benefit that is on: picked in a slot (`until: None`) or won as a trial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveBenefit {
    pub id: String,
    pub until: Option<i64>,
}

/// A parcel of free calls for one API (`api:<id>`) or one tier (`tier:<id>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeGrant {
    /// Idempotency key: the same ref is never added twice.
    #[serde(rename = "ref")]
    pub ref_: String,
    pub scope: String,
    pub calls: i64,
    pub until: Option<i64>,
}

/// Live counter of a free grant, kept by the AccountDO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeCounter {
    #[serde(rename = "ref")]
    pub ref_: String,
    pub scope: String,
    pub remaining: i64,
    pub until: Option<i64>,
}

/// The `POST /settings` body (internal-contracts §3). Settings stored or sent
/// before DEC-050 may carry `overage_allowed` and `cap_credits`; serde skips them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub plan_id: Option<String>,
    pub billing: Option<String>,
    pub status: String,
    pub period_start: Option<i64>,
    pub period_end: Option<i64>,
    /// Requests per second after rate benefits.
    pub rps: i64,
    pub tiers_allowed: Vec<String>,
    pub benefits: Vec<ActiveBenefit>,
    pub free_grants: Vec<FreeGrant>,
}

impl Settings {
    /// Whether a live benefit removes Snapfzz branding from rendered images.
    pub fn white_label(&self, p: &Pricing, now: i64) -> bool {
        self.benefits
            .iter()
            .filter(|a| benefit_live(a, now))
            .filter_map(|a| p.benefit(&a.id))
            .any(|b| b.effect == BenefitEffect::WhiteLabel)
    }

    /// Settings of an account with no plan: the LITE tiers and rate.
    pub fn free(p: &Pricing) -> Settings {
        let lite = &p.plans[0];
        Settings {
            plan_id: None,
            billing: None,
            status: "none".into(),
            period_start: None,
            period_end: None,
            rps: lite.rate_limit_rps,
            tiers_allowed: lite.tiers_allowed.clone(),
            benefits: Vec::new(),
            free_grants: Vec::new(),
        }
    }

    /// Settings of the test balance: fixed limits from `plans.json` `test_mode`.
    pub fn test(p: &Pricing) -> Settings {
        Settings {
            plan_id: None,
            billing: None,
            status: "test".into(),
            period_start: None,
            period_end: None,
            rps: p.test_mode.rate_limit_rps,
            tiers_allowed: p.test_mode.tiers_allowed.clone(),
            benefits: Vec::new(),
            free_grants: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    pub benefit: String,
    pub until: i64,
}

/// The subscription fields settings depend on.
#[derive(Debug, Clone)]
pub struct SubscriptionView {
    pub plan_id: String,
    pub billing: String,
    /// `active`, `past_due` or `canceled`.
    pub status: String,
    pub period_start: i64,
    pub period_end: i64,
    /// Plan won from a draw, and until when.
    pub upgrade: Option<(String, i64)>,
}

/// Days a past-due subscription keeps working before calls stop (FR-BL-3).
pub const GRACE_MS: i64 = 7 * 86_400_000;

/// Whether a subscription still gives its plan at `now`.
pub fn in_force(sub: &SubscriptionView, now: i64) -> bool {
    match sub.status.as_str() {
        "active" => true,
        "past_due" => now < sub.period_end + GRACE_MS,
        "canceled" => now < sub.period_end,
        _ => false,
    }
}

/// The plan an account runs on at `now`: its own, or the higher one from a draw.
pub fn effective_plan_id<'a>(p: &'a Pricing, sub: &'a SubscriptionView, now: i64) -> &'a str {
    if let Some((up, until)) = &sub.upgrade
        && *until > now
        && let (Some(a), Some(b)) = (p.plan_rank(up), p.plan_rank(&sub.plan_id))
        && a > b
    {
        return up;
    }
    &sub.plan_id
}

/// Benefits that are on at `now`: picked ones the plan allows, plus live trials.
pub fn active_benefits(
    p: &Pricing,
    plan_id: &str,
    selected: &[String],
    trials: &[Trial],
    now: i64,
) -> Vec<ActiveBenefit> {
    let rank = p.plan_rank(plan_id).unwrap_or(0);
    let allowed = |id: &str| {
        p.benefit(id).is_some_and(|b| {
            b.effect.implemented() && p.plan_rank(&b.min_plan).is_some_and(|r| r <= rank)
        })
    };
    let mut out: Vec<ActiveBenefit> = Vec::new();
    for id in selected {
        if allowed(id) && !out.iter().any(|a| a.id == *id) {
            out.push(ActiveBenefit {
                id: id.clone(),
                until: None,
            });
        }
    }
    for t in trials {
        // A trial gives the effect whatever the plan; it only needs to be implemented.
        let implemented = p
            .benefit(&t.benefit)
            .is_some_and(|b| b.effect.implemented());
        if implemented && t.until > now && !out.iter().any(|a| a.id == t.benefit) {
            out.push(ActiveBenefit {
                id: t.benefit.clone(),
                until: Some(t.until),
            });
        }
    }
    out
}

/// Settings for an account, from its subscription, picked benefits, trials
/// and free grants. Billing calls this and pushes the result on every plan
/// or benefit change, and on every renewal.
pub fn build_settings(
    p: &Pricing,
    now: i64,
    sub: Option<&SubscriptionView>,
    selected: &[String],
    trials: &[Trial],
    free: &[FreeGrant],
) -> Settings {
    let live_free: Vec<FreeGrant> = free
        .iter()
        .filter(|g| g.until.is_none_or(|u| u > now))
        .cloned()
        .collect();
    let Some(sub) = sub.filter(|s| in_force(s, now)) else {
        let mut s = Settings::free(p);
        s.benefits = active_benefits(p, "lite", &[], trials, now);
        s.rps = rate_with_benefits(p, s.rps, &s.benefits);
        s.free_grants = live_free;
        return s;
    };
    let plan_id = effective_plan_id(p, sub, now);
    let plan = p.plan(plan_id).unwrap_or(&p.plans[0]);
    let benefits = active_benefits(p, plan_id, selected, trials, now);
    let mut free_grants = live_free;
    free_grants.extend(monthly_grants(p, &benefits, sub));
    Settings {
        plan_id: Some(sub.plan_id.clone()),
        billing: Some(sub.billing.clone()),
        status: sub.status.clone(),
        period_start: Some(sub.period_start),
        period_end: Some(sub.period_end),
        rps: rate_with_benefits(p, plan.rate_limit_rps, &benefits),
        tiers_allowed: plan.tiers_allowed.clone(),
        benefits,
        free_grants,
    }
}

/// One free-call grant per period for each `monthly_free_calls` benefit that is on.
/// The ref carries the period, so the AccountDO adds each grant once, and a new
/// period gives a new one (the old one ends with its `until`).
pub fn monthly_grants(
    p: &Pricing,
    active: &[ActiveBenefit],
    sub: &SubscriptionView,
) -> Vec<FreeGrant> {
    active
        .iter()
        .filter_map(|a| {
            let b = p.benefit(&a.id)?;
            match &b.effect {
                BenefitEffect::MonthlyFreeCalls { api, calls, .. } => Some(FreeGrant {
                    ref_: format!("monthly:{}:{}", a.id, sub.period_start),
                    scope: format!("api:{api}"),
                    calls: *calls,
                    until: Some(sub.period_end),
                }),
                _ => None,
            }
        })
        .collect()
}

fn rate_with_benefits(p: &Pricing, base: i64, active: &[ActiveBenefit]) -> i64 {
    active
        .iter()
        .filter_map(|a| p.benefit(&a.id))
        .filter_map(|b| match b.effect {
            BenefitEffect::RateMultiplier { value } => Some(value.max(1)),
            _ => None,
        })
        .fold(base, |rps, m| rps * m)
}

/// Price of one call, and which free counter it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallPrice {
    pub credits: i64,
    /// Ref of the free counter that pays for this call.
    pub free_ref: Option<String>,
}

fn benefit_live(a: &ActiveBenefit, now: i64) -> bool {
    a.until.is_none_or(|u| u > now)
}

/// What a call costs after benefits and free calls (FR-CR-9), in this order:
/// free APIs, free-call counters (API scope first, then tier), then the
/// cheapest credits multiplier.
pub fn price_call(
    p: &Pricing,
    settings: &Settings,
    counters: &[FreeCounter],
    api_id: &str,
    tier: &str,
    list: i64,
    now: i64,
) -> CallPrice {
    let effects: Vec<&BenefitEffect> = settings
        .benefits
        .iter()
        .filter(|a| benefit_live(a, now))
        .filter_map(|a| p.benefit(&a.id))
        .map(|b| &b.effect)
        .filter(|e| e.implemented())
        .collect();
    let free_api = effects
        .iter()
        .any(|e| matches!(e, BenefitEffect::FreeApis { apis } if apis.iter().any(|a| a == api_id)));
    if free_api {
        return CallPrice {
            credits: 0,
            free_ref: None,
        };
    }
    let live = |c: &&FreeCounter| c.remaining > 0 && c.until.is_none_or(|u| u > now);
    let pick = |scope: String| {
        counters
            .iter()
            .filter(live)
            .filter(|c| c.scope == scope)
            .min_by_key(|c| c.until.unwrap_or(i64::MAX))
    };
    if let Some(c) = pick(format!("api:{api_id}")).or_else(|| pick(format!("tier:{tier}"))) {
        return CallPrice {
            credits: 0,
            free_ref: Some(c.ref_.clone()),
        };
    }
    let pay_percent = effects
        .iter()
        .filter_map(|e| match e {
            BenefitEffect::CreditsMultiplier { percent, apis }
                if apis.iter().any(|a| a == api_id) =>
            {
                Some((*percent).clamp(0, 100))
            }
            _ => None,
        })
        .min()
        .unwrap_or(100);
    CallPrice {
        credits: (list * pay_percent + 99) / 100,
        free_ref: None,
    }
}

// perks that read the account's benefits at use time: logs export, x402 price, SLA, engineer
/// What an account's live benefits and plan give beyond credits and rate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Perks {
    /// Days every account's logs are kept (DEC-066).
    pub log_retention_days: i64,
    /// The account can download its logs as NDJSON (benefit `logs_export`).
    pub logs_export: bool,
    /// x402 calls cost the plan price, not the agent price.
    pub x402_plan_price: bool,
    /// Uptime commitment in percent: the better of the plan's and a benefit's.
    pub sla_percent: Option<f64>,
    /// Benefits that are a service from the team (`dedicated_engineer`), by id.
    pub services: Vec<String>,
}

/// The perks of an account at `now`. Settings keep only the benefit ids, so a
/// trial that ends stops giving its perk without a new push.
pub fn perks(p: &Pricing, settings: &Settings, now: i64) -> Perks {
    let mut out = Perks {
        log_retention_days: p.logs.retention_days,
        logs_export: false,
        x402_plan_price: false,
        sla_percent: settings
            .plan_id
            .as_deref()
            .and_then(|id| p.plan(id))
            .and_then(|pl| pl.sla),
        services: Vec::new(),
    };
    for a in settings.benefits.iter().filter(|a| benefit_live(a, now)) {
        let Some(b) = p.benefit(&a.id).filter(|b| b.effect.implemented()) else {
            continue;
        };
        match &b.effect {
            BenefitEffect::LogsExport => out.logs_export = true,
            BenefitEffect::X402PlanPrice => out.x402_plan_price = true,
            BenefitEffect::Sla { percent } => {
                out.sla_percent = Some(out.sla_percent.map_or(*percent, |s| s.max(*percent)));
            }
            BenefitEffect::Service => out.services.push(b.id.clone()),
            _ => {}
        }
    }
    out
}

/// Credits (millicredits) one call costs over x402: the plan price times the
/// agent multiplier from `plans.json`, or the plan price with `x402_no_markup`.
pub fn x402_price(p: &Pricing, perks: &Perks, list: i64) -> i64 {
    if perks.x402_plan_price {
        list
    } else {
        list.saturating_mul(p.x402.markup_multiplier.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(plan: &str) -> SubscriptionView {
        SubscriptionView {
            plan_id: plan.into(),
            billing: "month".into(),
            status: "active".into(),
            period_start: 0,
            period_end: 1_000_000,
            upgrade: None,
        }
    }
    fn sel(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn settings_follow_the_plan() {
        let p = Pricing::get();
        let s = build_settings(p, 10, Some(&sub("pro")), &sel(&["rate_x2"]), &[], &[]);
        assert_eq!(s.plan_id.as_deref(), Some("pro"));
        assert_eq!(s.rps, 500, "rate_x2 doubles PRO's 250");
        assert!(s.tiers_allowed.contains(&"container".to_string()));
        let none = build_settings(p, 10, None, &[], &[], &[]);
        assert_eq!(none.plan_id, None);
        assert_eq!(none.tiers_allowed, vec!["instant", "light", "document"]);
    }

    #[test]
    fn benefits_above_the_plan_or_not_implemented_are_off() {
        let p = Pricing::get();
        // merkle_monthly and priority_queue need PRO.
        let s = build_settings(
            p,
            10,
            Some(&sub("lite")),
            &sel(&["merkle_monthly", "priority_queue", "wallet_x2"]),
            &[],
            &[],
        );
        assert_eq!(
            s.benefits.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            vec!["wallet_x2"]
        );
        let s = build_settings(
            p,
            10,
            Some(&sub("pro")),
            &sel(&["merkle_monthly", "priority_queue"]),
            &[],
            &[],
        );
        assert_eq!(s.benefits.len(), 2, "both are implemented (jobs ship)");
    }

    #[test]
    fn monthly_free_calls_become_one_grant_per_period() {
        let p = Pricing::get();
        let s = build_settings(
            p,
            10,
            Some(&sub("pro")),
            &sel(&["merkle_monthly"]),
            &[],
            &[],
        );
        assert_eq!(s.free_grants.len(), 1);
        let g = &s.free_grants[0];
        assert_eq!(g.ref_, "monthly:merkle_monthly:0");
        assert_eq!(g.scope, "api:evm.merkle.distribution");
        assert_eq!((g.calls, g.until), (1, Some(1_000_000)));
        // A new period has a new ref, so the counter is filled again.
        let mut next = sub("pro");
        next.period_start = 1_000_000;
        next.period_end = 2_000_000;
        let s2 = build_settings(
            p,
            1_000_010,
            Some(&next),
            &sel(&["merkle_monthly"]),
            &[],
            &[],
        );
        assert_eq!(s2.free_grants[0].ref_, "monthly:merkle_monthly:1000000");
        // Not picked: no grant.
        assert!(
            build_settings(p, 10, Some(&sub("pro")), &[], &[], &[])
                .free_grants
                .is_empty()
        );
    }

    #[test]
    fn a_priority_trial_from_a_draw_switches_the_perk_on_until_it_ends() {
        let p = Pricing::get();
        let t = [Trial {
            benefit: "priority_queue".into(),
            until: 100,
        }];
        let on = build_settings(p, 50, Some(&sub("lite")), &[], &t, &[]);
        assert!(on.benefits.iter().any(|b| b.id == "priority_queue"));
        let off = build_settings(p, 100, Some(&sub("lite")), &[], &t, &[]);
        assert!(off.benefits.is_empty());
    }

    #[test]
    fn white_label_is_a_pro_benefit_that_marks_the_account() {
        let p = Pricing::get();
        let pro = build_settings(
            p,
            10,
            Some(&sub("pro")),
            &sel(&["white_label_cards"]),
            &[],
            &[],
        );
        assert!(pro.white_label(p, 10));
        let lite = build_settings(
            p,
            10,
            Some(&sub("lite")),
            &sel(&["white_label_cards"]),
            &[],
            &[],
        );
        assert!(!lite.white_label(p, 10));
        assert!(!settings_with(&["wallet_x2"]).white_label(p, 10));
    }

    #[test]
    fn a_pnl_trial_makes_the_visual_apis_free_until_it_ends() {
        let p = Pricing::get();
        let t = [Trial {
            benefit: "pnl_unlimited".into(),
            until: 100,
        }];
        let s = build_settings(p, 50, Some(&sub("lite")), &[], &t, &[]);
        for api in ["multi.card.pnl", "multi.chart.render"] {
            assert_eq!(
                price_call(p, &s, &[], api, "light", 5, 50).credits,
                0,
                "{api}"
            );
            assert_eq!(
                price_call(p, &s, &[], api, "light", 5, 100).credits,
                5,
                "{api}"
            );
        }
        assert_eq!(
            price_call(p, &s, &[], "multi.flow.render", "light", 5, 50).credits,
            5
        );
    }

    #[test]
    fn trials_expire() {
        let p = Pricing::get();
        let t = [Trial {
            benefit: "pnl_unlimited".into(),
            until: 100,
        }];
        assert_eq!(
            build_settings(p, 50, Some(&sub("lite")), &[], &t, &[])
                .benefits
                .len(),
            1
        );
        assert_eq!(
            build_settings(p, 100, Some(&sub("lite")), &[], &t, &[])
                .benefits
                .len(),
            0
        );
        // A trial works for an account with no plan too.
        assert_eq!(build_settings(p, 50, None, &[], &t, &[]).benefits.len(), 1);
    }

    #[test]
    fn grace_and_cancel() {
        let p = Pricing::get();
        let mut s = sub("pro");
        s.status = "past_due".into();
        assert!(
            build_settings(p, s.period_end + GRACE_MS - 1, Some(&s), &[], &[], &[])
                .plan_id
                .is_some()
        );
        assert!(
            build_settings(p, s.period_end + GRACE_MS, Some(&s), &[], &[], &[])
                .plan_id
                .is_none()
        );
        let late = build_settings(p, s.period_end + 1, Some(&s), &[], &[], &[]);
        assert!(
            late.plan_id.is_some(),
            "a past-due plan runs through the grace period"
        );
        s.status = "canceled".into();
        let live = build_settings(p, s.period_end - 1, Some(&s), &[], &[], &[]);
        assert!(live.plan_id.is_some(), "a canceled plan runs to period end");
        assert!(
            build_settings(p, s.period_end, Some(&s), &[], &[], &[])
                .plan_id
                .is_none()
        );
    }

    #[test]
    fn plan_upgrade_from_a_draw() {
        let p = Pricing::get();
        let mut s = sub("lite");
        s.upgrade = Some(("pro".into(), 500));
        let up = build_settings(p, 10, Some(&s), &[], &[], &[]);
        assert!(up.tiers_allowed.contains(&"heavy".to_string()));
        assert_eq!(up.rps, 250);
        assert_eq!(up.plan_id.as_deref(), Some("lite"));
        let after = build_settings(p, 500, Some(&s), &[], &[], &[]);
        assert_eq!(after.rps, 50);
    }

    fn settings_with(ids: &[&str]) -> Settings {
        build_settings(Pricing::get(), 10, Some(&sub("pro")), &sel(ids), &[], &[])
    }

    #[test]
    fn settings_sent_with_overage_fields_still_load() {
        let mut old = serde_json::to_value(settings_with(&[])).unwrap();
        old["overage_allowed"] = true.into();
        old["cap_credits"] = serde_json::Value::Null;
        let s: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(s, settings_with(&[]));
    }

    #[test]
    fn free_api_benefit() {
        let p = Pricing::get();
        let s = settings_with(&["pnl_unlimited"]);
        assert_eq!(
            price_call(p, &s, &[], "multi.card.pnl", "document", 20, 10).credits,
            0
        );
        assert_eq!(
            price_call(p, &s, &[], "multi.chart.render", "document", 20, 10).credits,
            0
        );
        assert_eq!(
            price_call(p, &s, &[], "evm.tx.decode", "instant", 1, 10).credits,
            1
        );
    }

    #[test]
    fn credits_multiplier_pays_half() {
        let p = Pricing::get();
        let s = settings_with(&["wallet_x2"]);
        assert_eq!(
            price_call(p, &s, &[], "multi.tx.build", "light", 5, 10).credits,
            3
        );
        assert_eq!(
            price_call(p, &s, &[], "evm.tx.decode", "instant", 1, 10).credits,
            1
        );
        assert_eq!(
            price_call(p, &s, &[], "multi.tx.build", "heavy", 50, 10).credits,
            25
        );
        assert_eq!(
            price_call(p, &s, &[], "evm.abi.encode", "light", 5, 10).credits,
            5
        );
    }

    #[test]
    fn free_counters_by_api_then_tier() {
        let p = Pricing::get();
        let s = settings_with(&[]);
        let counters = vec![
            FreeCounter {
                ref_: "t".into(),
                scope: "tier:document".into(),
                remaining: 2,
                until: None,
            },
            FreeCounter {
                ref_: "a".into(),
                scope: "api:multi.tax.report".into(),
                remaining: 1,
                until: Some(100),
            },
            FreeCounter {
                ref_: "x".into(),
                scope: "api:multi.tax.report".into(),
                remaining: 0,
                until: None,
            },
        ];
        let c = price_call(p, &s, &counters, "multi.tax.report", "heavy", 50, 10);
        assert_eq!((c.credits, c.free_ref.as_deref()), (0, Some("a")));
        // The API counter has expired: no free call for a heavy tier.
        let c = price_call(p, &s, &counters, "multi.tax.report", "heavy", 50, 100);
        assert_eq!((c.credits, c.free_ref), (50, None));
        let c = price_call(p, &s, &counters, "multi.doc.pdf", "document", 20, 10);
        assert_eq!((c.credits, c.free_ref.as_deref()), (0, Some("t")));
    }

    #[test]
    fn perks_follow_the_live_benefits() {
        let p = Pricing::get();
        let base = build_settings(p, 10, Some(&sub("max")), &[], &[], &[]);
        let none = perks(p, &base, 10);
        assert_eq!(none.log_retention_days, 365);
        assert!(!none.logs_export && !none.x402_plan_price && none.services.is_empty());
        let picked = build_settings(
            p,
            10,
            Some(&sub("max")),
            &sel(&[
                "logs_export",
                "x402_no_markup",
                "sla_9999",
                "dedicated_engineer",
            ]),
            &[],
            &[],
        );
        let got = perks(p, &picked, 10);
        assert_eq!(got.log_retention_days, 365, "a year for everyone");
        assert!(got.logs_export);
        assert!(got.x402_plan_price);
        assert_eq!(got.sla_percent, Some(99.99));
        assert_eq!(got.services, vec!["dedicated_engineer".to_string()]);
        assert_eq!(x402_price(p, &none, 5), 5 * p.x402.markup_multiplier);
        assert_eq!(x402_price(p, &got, 5), 5);
    }

    #[test]
    fn a_plan_below_the_benefit_gets_no_perk_and_a_trial_ends() {
        let p = Pricing::get();
        let lite = build_settings(
            p,
            10,
            Some(&sub("lite")),
            &sel(&["sla_9999", "dedicated_engineer"]),
            &[],
            &[],
        );
        let got = perks(p, &lite, 10);
        assert_eq!((got.sla_percent, got.services.len()), (None, 0), "MAX only");
        let trial = Trial {
            benefit: "logs_export".into(),
            until: 100,
        };
        let s = build_settings(p, 10, Some(&sub("lite")), &[], &[trial], &[]);
        assert!(perks(p, &s, 50).logs_export);
        assert!(!perks(p, &s, 100).logs_export, "the trial ended");
    }
}
