//! Quotes for plans and top-ups. Every number comes from `packages/pricing`
//! (ADR-010); money is integer USD cents.

use crate::errors::{TOPUP_OUT_OF_RANGE, UNKNOWN_PLAN};
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::pricing::{Plan, Pricing, Promotion};
use snapfzz_shared_core::time::parse_rfc3339;
use snapfzz_shared_core::{ApiError, ApiResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Billing {
    Month,
    Year,
}

impl Billing {
    pub fn as_str(self) -> &'static str {
        match self {
            Billing::Month => "month",
            Billing::Year => "year",
        }
    }
    pub fn parse(s: &str) -> Option<Billing> {
        match s {
            "month" => Some(Billing::Month),
            "year" => Some(Billing::Year),
            _ => None,
        }
    }
    /// Months in one period.
    pub fn months(self) -> i64 {
        match self {
            Billing::Month => 1,
            Billing::Year => 12,
        }
    }
    /// The name promotions use (`monthly`, `yearly`).
    fn offer_name(self) -> &'static str {
        match self {
            Billing::Month => "monthly",
            Billing::Year => "yearly",
        }
    }
}

/// What the buyer already has. Promotions only apply to new subscriptions and upgrades.
#[derive(Debug, Clone, Copy, Default)]
pub struct QuoteContext<'a> {
    pub current_plan: Option<&'a str>,
    /// A won "next invoice" discount, in basis points, still unused.
    pub pending_discount_bps: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanQuote {
    pub plan_id: String,
    pub billing: Billing,
    pub list_usd_cents: i64,
    pub discount_usd_cents: i64,
    pub total_usd_cents: i64,
    pub promotion_id: Option<String>,
    pub promotion_months: Option<i64>,
    /// Millicredits granted each month.
    pub credits_month: i64,
    /// Part of `discount_usd_cents` that comes from a won next-invoice discount.
    pub next_invoice_discount_usd_cents: i64,
}

/// `amount * pct / 100`, rounded half up.
fn percent_of(amount: i64, pct: i64) -> i64 {
    (amount * pct + 50) / 100
}

/// The promotion live at `now_ms` for a plan, if any. `ends_at` is exclusive.
pub fn active_promotion<'a>(p: &'a Pricing, plan_id: &str, now_ms: i64) -> Option<&'a Promotion> {
    p.promotions.iter().find(|pr| {
        let (Some(start), Some(end)) = (parse_rfc3339(&pr.starts_at), parse_rfc3339(&pr.ends_at))
        else {
            return false;
        };
        start <= now_ms && now_ms < end && pr.plans.iter().any(|x| x == plan_id)
    })
}

/// Whether the buyer qualifies for a promotion: always for new subscriptions,
/// and for upgrades when the promotion is limited to new subscriptions.
fn eligible(p: &Pricing, promo: &Promotion, plan_id: &str, current: Option<&str>) -> bool {
    if !promo.new_subscriptions_only {
        return true;
    }
    match current {
        None => true,
        Some(cur) => match (p.plan_rank(cur), p.plan_rank(plan_id)) {
            (Some(c), Some(t)) => t > c,
            _ => false,
        },
    }
}

pub fn quote_plan(
    p: &Pricing,
    plan_id: &str,
    billing: Billing,
    now_ms: i64,
    ctx: &QuoteContext,
) -> ApiResult<PlanQuote> {
    let plan = p
        .plan(plan_id)
        .ok_or_else(|| ApiError::of(&UNKNOWN_PLAN).with_field("plan_id"))?;
    let monthly = plan.price_usd_month * 100;
    let list = monthly * billing.months();
    let promo = active_promotion(p, plan_id, now_ms)
        .filter(|pr| eligible(p, pr, plan_id, ctx.current_plan));
    let offer = promo.and_then(|pr| {
        pr.offers
            .iter()
            .find(|o| o.billing == billing.offer_name())
            .map(|o| (pr, o))
    });
    // A yearly promotion replaces the standard annual discount.
    let pct = match (offer, billing) {
        (Some((_, o)), _) => o.percent_off,
        (None, Billing::Year) => p.annual.discount_pct(),
        (None, Billing::Month) => 0,
    };
    let promo_discount = percent_of(list, pct);
    let after_promo = list - promo_discount;
    let next = if ctx.pending_discount_bps > 0 {
        (after_promo * ctx.pending_discount_bps.min(10_000) + 5_000) / 10_000
    } else {
        0
    };
    Ok(PlanQuote {
        plan_id: plan.id.clone(),
        billing,
        list_usd_cents: list,
        discount_usd_cents: promo_discount + next,
        total_usd_cents: after_promo - next,
        promotion_id: offer.map(|(pr, _)| pr.id.clone()),
        promotion_months: offer.map(|(_, o)| match billing {
            Billing::Year => 12,
            Billing::Month => o.duration_months,
        }),
        credits_month: plan.credits_month.mc(),
        next_invoice_discount_usd_cents: next,
    })
}

/// The least a subscription cycle payment may be before tax, from config: the
/// plan's list price for the period less the standard annual discount, or less
/// the offer of the promotion the subscription started under, whichever is
/// lower. Won next-invoice discounts are settled as refunds, never in the
/// charge. `None` for an unknown plan.
pub fn renewal_floor_cents(
    p: &Pricing,
    plan_id: &str,
    billing: Billing,
    promotion_id: Option<&str>,
) -> Option<i64> {
    let plan = p.plan(plan_id)?;
    let list = plan.price_usd_month * 100 * billing.months();
    let standard = match billing {
        Billing::Year => list - percent_of(list, p.annual.discount_pct()),
        Billing::Month => list,
    };
    let promo = promotion_id
        .and_then(|id| p.promotions.iter().find(|pr| pr.id == id))
        .and_then(|pr| pr.offers.iter().find(|o| o.billing == billing.offer_name()))
        .map(|o| list - percent_of(list, o.percent_off));
    Some(promo.map_or(standard, |x| x.min(standard)))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopupQuote {
    /// Millicredits bought.
    pub credits: i64,
    pub amount_usd_cents: i64,
}

/// A top-up of `credits` millicredits: inside the config limits and a whole
/// number of steps.
pub fn quote_topup(p: &Pricing, credits: i64) -> ApiResult<TopupQuote> {
    let t = &p.topup;
    let step = t.step_credits.mc().max(1);
    if credits < t.min_credits.mc() || credits > t.max_credits.mc() || credits % step != 0 {
        return Err(ApiError::new(
            &TOPUP_OUT_OF_RANGE,
            format!(
                "Top up between {} and {} credits, in steps of {}.",
                t.min_credits, t.max_credits, t.step_credits
            ),
        )
        .with_field("credits")
        .with("min_credits", t.min_credits.to_string())
        .with("max_credits", t.max_credits.to_string())
        .with("step_credits", t.step_credits.to_string()));
    }
    // Cents per 1,000 credits is cents per 1,000,000 mc. Ceiling, so a step
    // never costs a fraction of a cent less than list.
    let amount = (credits * t.usd_cents_per_thousand_credits + 999_999) / 1_000_000;
    Ok(TopupQuote {
        credits,
        amount_usd_cents: amount,
    })
}

/// What `used` millicredits of overage cost at `usd_per_thousand_credits`, in
/// USD cents, rounded up so a used fraction of a cent is never free.
pub fn overage_cents(used: i64, usd_per_thousand_credits: i64) -> i64 {
    // Cents per 1,000 credits is cents per 1,000,000 mc.
    let cents_per_million_mc = usd_per_thousand_credits.saturating_mul(100);
    let total = i128::from(used.max(0)) * i128::from(cents_per_million_mc);
    i64::try_from((total + 999_999) / 1_000_000).unwrap_or(i64::MAX)
}

/// Benefit slots and draws one period of a plan brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Perks {
    pub slots: i64,
    pub pulls: i64,
}

pub fn perks(p: &Pricing, plan: &Plan, billing: Billing) -> Perks {
    match billing {
        Billing::Year => Perks {
            slots: plan.benefit_slots + p.annual.extra_benefit_slots,
            pulls: plan.gacha_pulls_month * p.annual.gacha_pulls_multiplier,
        },
        Billing::Month => Perks {
            slots: plan.benefit_slots,
            pulls: plan.gacha_pulls_month,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: i64 = 1_790_000_000_000; // 2026-09
    fn during() -> i64 {
        parse_rfc3339("2026-12-20T00:00:00Z").unwrap_or(0)
    }

    #[test]
    fn standard_prices() {
        let p = Pricing::get();
        let q = quote_plan(p, "pro", Billing::Month, BEFORE, &QuoteContext::default()).unwrap();
        assert_eq!(
            (q.list_usd_cents, q.discount_usd_cents, q.total_usd_cents),
            (14_900, 0, 14_900)
        );
        assert_eq!(q.promotion_id, None);
        // Yearly: 12 months at list, minus the 20% annual discount.
        let y = quote_plan(p, "pro", Billing::Year, BEFORE, &QuoteContext::default()).unwrap();
        assert_eq!(y.list_usd_cents, 178_800);
        assert_eq!(y.total_usd_cents, 143_040);
        assert_eq!(y.discount_usd_cents, 35_760);
    }

    #[test]
    fn year_end_sale_replaces_the_annual_discount() {
        let p = Pricing::get();
        let y = quote_plan(p, "lite", Billing::Year, during(), &QuoteContext::default()).unwrap();
        assert_eq!(y.total_usd_cents, 34_800 * 45 / 100);
        assert_eq!(y.promotion_id.as_deref(), Some("year-end-2026"));
        assert_eq!(y.promotion_months, Some(12));
        let m = quote_plan(
            p,
            "lite",
            Billing::Month,
            during(),
            &QuoteContext::default(),
        )
        .unwrap();
        assert_eq!(m.total_usd_cents, 1_885);
        assert_eq!(m.promotion_months, Some(3));
    }

    #[test]
    fn promotion_is_for_new_subscriptions_and_upgrades() {
        let p = Pricing::get();
        let same = QuoteContext {
            current_plan: Some("pro"),
            pending_discount_bps: 0,
        };
        assert_eq!(
            quote_plan(p, "pro", Billing::Month, during(), &same)
                .unwrap()
                .promotion_id,
            None
        );
        let down = QuoteContext {
            current_plan: Some("max"),
            pending_discount_bps: 0,
        };
        assert_eq!(
            quote_plan(p, "pro", Billing::Month, during(), &down)
                .unwrap()
                .promotion_id,
            None
        );
        let up = QuoteContext {
            current_plan: Some("lite"),
            pending_discount_bps: 0,
        };
        assert!(
            quote_plan(p, "pro", Billing::Month, during(), &up)
                .unwrap()
                .promotion_id
                .is_some()
        );
        // Ends exclusive.
        let end = parse_rfc3339("2027-01-06T00:00:00Z").unwrap_or(0);
        assert_eq!(
            quote_plan(p, "pro", Billing::Month, end, &QuoteContext::default())
                .unwrap()
                .promotion_id,
            None
        );
    }

    #[test]
    fn next_invoice_discount_stacks_after_promotion() {
        let p = Pricing::get();
        let ctx = QuoteContext {
            current_plan: None,
            pending_discount_bps: 5_000,
        };
        let q = quote_plan(p, "pro", Billing::Month, BEFORE, &ctx).unwrap();
        assert_eq!(q.total_usd_cents, 7_450);
        assert_eq!(q.next_invoice_discount_usd_cents, 7_450);
        assert_eq!(q.discount_usd_cents, 7_450);
        assert_eq!(q.list_usd_cents - q.discount_usd_cents, q.total_usd_cents);
    }

    #[test]
    fn renewal_floor_comes_from_config() {
        let p = Pricing::get();
        let plan = p.plan("pro").unwrap();
        let list = plan.price_usd_month * 100;
        assert_eq!(
            renewal_floor_cents(p, "pro", Billing::Month, None),
            Some(list)
        );
        let year = list * 12;
        assert_eq!(
            renewal_floor_cents(p, "pro", Billing::Year, None),
            Some(year - percent_of(year, p.annual.discount_pct()))
        );
        // A subscription that started under a promotion may renew at its price.
        assert_eq!(
            renewal_floor_cents(p, "pro", Billing::Month, Some("year-end-2026")),
            Some(list - percent_of(list, 35))
        );
        // An unknown promotion id changes nothing; an unknown plan has no floor.
        assert_eq!(
            renewal_floor_cents(p, "pro", Billing::Month, Some("nope")),
            Some(list)
        );
        assert_eq!(renewal_floor_cents(p, "gold", Billing::Month, None), None);
    }

    #[test]
    fn unknown_plan() {
        let e = quote_plan(
            Pricing::get(),
            "gold",
            Billing::Month,
            0,
            &QuoteContext::default(),
        )
        .unwrap_err();
        assert_eq!(e.code(), "billing.unknown_plan");
    }

    #[test]
    fn topup_limits_and_price() {
        let p = Pricing::get();
        assert_eq!(quote_topup(p, 5_000_000).unwrap().amount_usd_cents, 6_000);
        assert_eq!(quote_topup(p, 1_000_000).unwrap().amount_usd_cents, 1_200);
        assert_eq!(quote_topup(p, 1_100_000).unwrap().amount_usd_cents, 1_320);
        for bad in [0, 999_999, 1_050_000, 500_100_000, 600_000_000, -1] {
            assert_eq!(
                quote_topup(p, bad).unwrap_err().code(),
                "billing.topup_out_of_range",
                "{bad}"
            );
        }
    }

    #[test]
    fn perks_follow_annual_rules() {
        let p = Pricing::get();
        let pro = p.plan("pro").unwrap();
        assert_eq!(perks(p, pro, Billing::Month), Perks { slots: 3, pulls: 3 });
        assert_eq!(perks(p, pro, Billing::Year), Perks { slots: 4, pulls: 6 });
    }

    #[test]
    fn overage_is_billed_per_thousand_credits_rounded_up() {
        // 12 USD per 1,000 credits is 1.2 cents a credit.
        assert_eq!(overage_cents(1_000_000, 12), 1_200);
        assert_eq!(overage_cents(0, 12), 0);
        assert_eq!(overage_cents(-5, 12), 0);
        assert_eq!(overage_cents(1, 12), 1, "a millicredit is never free");
        assert_eq!(overage_cents(i64::MAX, i64::MAX), i64::MAX, "no overflow");
    }
}
