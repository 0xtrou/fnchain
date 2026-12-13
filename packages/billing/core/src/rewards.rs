//! What a draw reward does (FR-GA-5): every effect type in `gacha.json`
//! becomes one or more awards that the billing Worker applies.

use fnchain_shared_core::pricing::{Pricing, RewardEffect};
use fnchain_shared_core::time::add_months;

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, PartialEq)]
pub enum Award {
    /// Bonus credits as a lot. `expires_at: None` keeps them until spent.
    Credits {
        amount: i64,
        expires_at: Option<i64>,
    },
    /// A benefit that is on until `until`, whatever the picked slots.
    Trial { benefit: String, until: i64 },
    /// Free calls for `api:<id>` or `tier:<id>`.
    FreeCalls {
        scope: String,
        calls: i64,
        until: Option<i64>,
    },
    /// Extra benefit slots for this period.
    Slots { count: i64 },
    /// A discount on the next subscription invoice, in basis points.
    DiscountNextInvoice { bps: i64 },
    /// The next plan up until `until`, with the difference in credits as a bonus lot.
    PlanUpgrade {
        plan_id: String,
        until: i64,
        credits: i64,
    },
}

/// What a reward needs to know about the account.
#[derive(Debug, Clone, Copy)]
pub struct RewardCtx<'a> {
    pub plan_id: &'a str,
    /// End of the current credit period ("this month").
    pub period_end: i64,
    pub now: i64,
}

pub fn awards(p: &Pricing, effect: &RewardEffect, ctx: &RewardCtx) -> Vec<Award> {
    let plan_credits = p.plan(ctx.plan_id).map_or(0, |pl| pl.credits_month.mc());
    match effect {
        RewardEffect::CreditsPct { value } => vec![Award::Credits {
            amount: plan_credits * RewardEffect::bps(*value) / 10_000,
            expires_at: Some(ctx.period_end),
        }],
        RewardEffect::CreditsFlat { value } => {
            vec![Award::Credits {
                amount: value.mc(),
                expires_at: None,
            }]
        }
        RewardEffect::BenefitTrial { benefit, days } => vec![Award::Trial {
            benefit: benefit.clone(),
            until: ctx.now + days * DAY_MS,
        }],
        RewardEffect::FreeCalls { tier, calls } => vec![Award::FreeCalls {
            scope: format!("tier:{tier}"),
            calls: *calls,
            until: None,
        }],
        RewardEffect::FreeJobs { api, jobs } => vec![Award::FreeCalls {
            scope: format!("api:{api}"),
            calls: *jobs,
            until: None,
        }],
        RewardEffect::BenefitSlot { value } => vec![Award::Slots { count: *value }],
        RewardEffect::DiscountNextInvoice { value } => {
            vec![Award::DiscountNextInvoice {
                bps: RewardEffect::bps(*value),
            }]
        }
        RewardEffect::Bundle { bundle } => p
            .bundle(bundle)
            .map(|b| {
                b.grants
                    .iter()
                    // Bundles do not nest; the config check rejects it.
                    .filter(|g| !matches!(g, RewardEffect::Bundle { .. }))
                    .flat_map(|g| awards(p, g, ctx))
                    .collect()
            })
            .unwrap_or_default(),
        RewardEffect::PlanUpgrade {
            months,
            fallback_on_top_plan,
        } => {
            let next = p.plan_rank(ctx.plan_id).and_then(|r| p.plans.get(r + 1));
            match next {
                Some(n) => vec![Award::PlanUpgrade {
                    plan_id: n.id.clone(),
                    until: add_months(ctx.now, *months),
                    credits: (n.credits_month.mc() - plan_credits).max(0),
                }],
                None => awards(p, fallback_on_top_plan, ctx),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(plan: &str) -> RewardCtx<'_> {
        RewardCtx {
            plan_id: plan,
            period_end: 5_000,
            now: 1_000,
        }
    }

    #[test]
    fn every_reward_in_config_has_an_effect() {
        let p = Pricing::get();
        for r in &p.gacha.rewards {
            for plan in ["lite", "pro", "max"] {
                let a = awards(p, &r.effect, &ctx(plan));
                assert!(!a.is_empty(), "{} on {plan} does nothing", r.id);
            }
        }
    }

    #[test]
    fn plus_25_percent_reward_gives_a_quarter_of_the_plan_until_period_end() {
        let p = Pricing::get();
        let r = p.reward("credits_bonus_25_month").unwrap();
        assert_eq!(p.rarity_rank(&r.rarity), p.rarity_rank("epic"));
        for (plan, mc) in [("lite", 750_000), ("pro", 5_000_000), ("max", 25_000_000)] {
            assert_eq!(
                awards(p, &r.effect, &ctx(plan)),
                vec![Award::Credits {
                    amount: mc,
                    expires_at: Some(5_000)
                }],
                "{plan}"
            );
        }
        assert!(p.reward("vanity_medium").is_none() && p.benefit("vanity_easy").is_none());
    }

    #[test]
    fn credits_are_a_share_of_the_plan() {
        // Awards are millicredits: 15% of PRO's 20,000 credits is 3,000 credits.
        let p = Pricing::get();
        let a = awards(p, &RewardEffect::CreditsPct { value: 0.15 }, &ctx("pro"));
        assert_eq!(
            a,
            vec![Award::Credits {
                amount: 3_000_000,
                expires_at: Some(5_000)
            }]
        );
        let a = awards(p, &RewardEffect::CreditsPct { value: 0.03 }, &ctx("lite"));
        assert_eq!(
            a,
            vec![Award::Credits {
                amount: 90_000,
                expires_at: Some(5_000)
            }]
        );
        let a = awards(
            p,
            &RewardEffect::CreditsFlat {
                value: fnchain_shared_core::credits::Credits::from_mc(100_000),
            },
            &ctx("lite"),
        );
        assert_eq!(
            a,
            vec![Award::Credits {
                amount: 100_000,
                expires_at: None
            }]
        );
    }

    #[test]
    fn trials_calls_slots_and_discount() {
        let p = Pricing::get();
        assert_eq!(
            awards(
                p,
                &RewardEffect::BenefitTrial {
                    benefit: "rate_x2".into(),
                    days: 14
                },
                &ctx("lite")
            ),
            vec![Award::Trial {
                benefit: "rate_x2".into(),
                until: 1_000 + 14 * DAY_MS
            }]
        );
        assert_eq!(
            awards(
                p,
                &RewardEffect::FreeCalls {
                    tier: "document".into(),
                    calls: 200
                },
                &ctx("lite")
            ),
            vec![Award::FreeCalls {
                scope: "tier:document".into(),
                calls: 200,
                until: None
            }]
        );
        assert_eq!(
            awards(
                p,
                &RewardEffect::FreeJobs {
                    api: "multi.tax.report".into(),
                    jobs: 1
                },
                &ctx("lite")
            ),
            vec![Award::FreeCalls {
                scope: "api:multi.tax.report".into(),
                calls: 1,
                until: None
            }]
        );
        assert_eq!(
            awards(p, &RewardEffect::BenefitSlot { value: 1 }, &ctx("lite")),
            vec![Award::Slots { count: 1 }]
        );
        assert_eq!(
            awards(
                p,
                &RewardEffect::DiscountNextInvoice { value: 0.5 },
                &ctx("lite")
            ),
            vec![Award::DiscountNextInvoice { bps: 5_000 }]
        );
    }

    #[test]
    fn plan_upgrade_goes_one_plan_up_and_falls_back_on_max() {
        let p = Pricing::get();
        let up = p
            .reward("plan_upgrade_1m")
            .map(|r| r.effect.clone())
            .unwrap();
        match awards(p, &up, &ctx("lite")).as_slice() {
            [
                Award::PlanUpgrade {
                    plan_id, credits, ..
                },
            ] => {
                assert_eq!(plan_id, "pro");
                assert_eq!(*credits, 17_000_000);
            }
            other => panic!("{other:?}"),
        }
        // On MAX the fallback gives 100% of the monthly credits.
        assert_eq!(
            awards(p, &up, &ctx("max")),
            vec![Award::Credits {
                amount: 100_000_000,
                expires_at: Some(5_000)
            }]
        );
    }

    #[test]
    fn bundle_expands_to_its_grants() {
        let p = Pricing::get();
        let a = awards(
            p,
            &RewardEffect::Bundle {
                bundle: "launch_pack".into(),
            },
            &ctx("pro"),
        );
        assert_eq!(a.len(), 4);
        assert!(a.contains(&Award::Credits {
            amount: 10_000_000,
            expires_at: None
        }));
        assert!(
            a.iter()
                .any(|x| matches!(x, Award::Trial { benefit, .. } if benefit == "priority_queue"))
        );
        assert!(
            awards(
                p,
                &RewardEffect::Bundle {
                    bundle: "nope".into()
                },
                &ctx("pro")
            )
            .is_empty()
        );
    }
}
