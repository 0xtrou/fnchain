//! Benefit selection (FR-BN-1, FR-BN-2) and what a `pay_url` should offer.

use crate::errors::{BENEFIT_UNAVAILABLE, TOO_MANY_BENEFITS};
use crate::quote::{Billing, perks};
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::{ApiError, ApiResult, codes};

/// Benefit slots in a period: the plan's, plus slots won from draws.
pub fn slots(p: &Pricing, plan_id: &str, billing: Billing, extra: i64) -> i64 {
    p.plan(plan_id).map_or(0, |pl| perks(p, pl, billing).slots) + extra
}

/// Check a selection against the plan and return it without duplicates.
pub fn validate(
    p: &Pricing,
    plan_id: &str,
    slots: i64,
    selected: &[String],
) -> ApiResult<Vec<String>> {
    let rank = p.plan_rank(plan_id).unwrap_or(0);
    let mut out: Vec<String> = Vec::new();
    for id in selected {
        let b = p
            .benefit(id)
            .filter(|b| b.effect.implemented())
            .ok_or_else(|| {
                ApiError::new(
                    &BENEFIT_UNAVAILABLE,
                    format!("Benefit {id} cannot be picked."),
                )
                .with_field("selected")
            })?;
        if p.plan_rank(&b.min_plan).is_some_and(|r| r > rank) {
            return Err(ApiError::new(
                &codes::FORBIDDEN_BENEFIT,
                format!(
                    "{} needs the {} plan or higher.",
                    b.name,
                    b.min_plan.to_uppercase()
                ),
            )
            .with("min_plan", b.min_plan.clone()));
        }
        if !out.contains(id) {
            out.push(id.clone());
        }
    }
    if out.len() as i64 > slots {
        return Err(ApiError::new(
            &TOO_MANY_BENEFITS,
            format!(
                "Your plan has {slots} benefit slot(s); {} were picked.",
                out.len()
            ),
        )
        .with_field("selected")
        .with("slots", slots));
    }
    Ok(out)
}

/// What a `pay_url` offers when a call is short of credits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaySuggestion {
    /// No plan yet: the smallest plan.
    Upgrade { plan_id: String },
    /// A plan, short of credits: a top-up that covers the call.
    /// Millicredits.
    Topup { credits: i64 },
}

pub fn suggest(p: &Pricing, plan_id: Option<&str>, required: i64) -> PaySuggestion {
    match plan_id {
        None => PaySuggestion::Upgrade {
            plan_id: p.plans[0].id.clone(),
        },
        Some(_) => {
            let t = &p.topup;
            let step = t.step_credits.mc().max(1);
            let stepped = (required + step - 1) / step * step;
            PaySuggestion::Topup {
                credits: t
                    .suggested_credits
                    .mc()
                    .max(stepped)
                    .clamp(t.min_credits.mc(), t.max_credits.mc()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn slots_follow_plan_billing_and_draws() {
        let p = Pricing::get();
        assert_eq!(slots(p, "lite", Billing::Month, 0), 1);
        assert_eq!(slots(p, "lite", Billing::Year, 1), 3);
        assert_eq!(slots(p, "max", Billing::Month, 0), 5);
    }

    #[test]
    fn validation_rules() {
        let p = Pricing::get();
        assert_eq!(
            validate(p, "lite", 1, &sel(&["rate_x2", "rate_x2"])).unwrap(),
            sel(&["rate_x2"])
        );
        assert_eq!(
            validate(p, "lite", 1, &sel(&["rate_x2", "wallet_x2"]))
                .unwrap_err()
                .code(),
            "billing.too_many_benefits"
        );
        // The job perks are implemented now, so they can be picked on their plan.
        assert_eq!(
            validate(p, "pro", 3, &sel(&["merkle_monthly", "priority_queue"])).unwrap(),
            sel(&["merkle_monthly", "priority_queue"])
        );
        assert_eq!(
            validate(p, "lite", 3, &sel(&["priority_queue"]))
                .unwrap_err()
                .code(),
            "forbidden_benefit"
        );
        // Listed but not implemented, and unknown ids, cannot be picked.
        assert_eq!(
            validate(p, "max", 5, &sel(&["white_label_cards"]))
                .unwrap_err()
                .code(),
            "billing.benefit_unavailable"
        );
        assert_eq!(
            validate(p, "max", 5, &sel(&["nope"])).unwrap_err().code(),
            "billing.benefit_unavailable"
        );
        assert_eq!(validate(p, "lite", 1, &[]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn every_implemented_benefit_is_pickable_on_its_min_plan() {
        let p = Pricing::get();
        for b in p.benefits.iter().filter(|b| b.effect.implemented()) {
            assert!(
                validate(p, &b.min_plan, 1, &sel(&[&b.id])).is_ok(),
                "{}",
                b.id
            );
        }
    }

    #[test]
    fn pay_suggestions() {
        let p = Pricing::get();
        assert_eq!(
            suggest(p, None, 5),
            PaySuggestion::Upgrade {
                plan_id: "lite".into()
            }
        );
        assert_eq!(
            suggest(p, Some("pro"), 5),
            PaySuggestion::Topup { credits: 5_000_000 }
        );
        assert_eq!(
            suggest(p, Some("pro"), 7_250_000),
            PaySuggestion::Topup { credits: 7_300_000 }
        );
        assert_eq!(
            suggest(p, Some("pro"), 900_000_000),
            PaySuggestion::Topup {
                credits: 500_000_000
            }
        );
    }
}
