//! Periods, renewal and rollover (FR-CR-5, FR-GA-1).
//!
//! A subscription has one *credit period* that is always a month: plan
//! credits, benefit picks and draws are granted once per credit period. A
//! yearly plan is paid once but still gets a grant every month, so billing
//! advances its credit period itself; a monthly plan renews when the provider
//! confirms the next payment.

use crate::quote::{Billing, perks};
use fnchain_shared_core::pricing::{BenefitEffect, Pricing};
use fnchain_shared_core::time::{add_months, civil_from_days, days_from_civil};

/// Start and end (exclusive) of the UTC calendar month holding `now`.
pub fn month_bounds(now: i64) -> (i64, i64) {
    let (y, m, _) = civil_from_days(now.div_euclid(86_400_000));
    let start = days_from_civil(y, m, 1) * 86_400_000;
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (start, days_from_civil(ny, nm, 1) * 86_400_000)
}

/// What starts a new credit period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// First payment of a subscription.
    Subscribe,
    /// A new payment for the same plan.
    Renew,
    /// The next month of a yearly plan.
    YearlyMonth,
    /// A different plan was bought.
    ChangePlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renewal {
    pub period_start: i64,
    pub period_end: i64,
    /// Plan credits for the new period.
    pub credits: i64,
    /// Unused plan credits are kept in a lot until this time.
    pub carry_until: Option<i64>,
    /// Draws granted for the new period.
    pub pulls: i64,
    /// Benefit slots of the plan for this period (draws may add more).
    pub slots: i64,
}

/// Months of rollover the picked benefits give; the longest wins.
pub fn rollover_months(p: &Pricing, active_benefits: &[String]) -> i64 {
    active_benefits
        .iter()
        .filter_map(|id| p.benefit(id))
        .filter_map(|b| match b.effect {
            BenefitEffect::Rollover { months } => Some(months),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// Extra percent of the plan's monthly credits the picked benefits give; the
/// effects add up. Only benefits the plan may use count.
pub fn credits_bonus_percent(p: &Pricing, plan_id: &str, active_benefits: &[String]) -> i64 {
    let rank = p.plan_rank(plan_id);
    active_benefits
        .iter()
        .filter_map(|id| p.benefit(id))
        .filter(|b| rank.is_some() && rank >= p.plan_rank(&b.min_plan))
        .filter_map(|b| match b.effect {
            BenefitEffect::MonthlyCreditsBonus { percent } => Some(percent),
            _ => None,
        })
        .sum()
}

/// Compute a renewal. `old_period_end` is the end of the period being closed;
/// `active_benefits` are the benefits on at the moment of renewal.
pub fn renewal(
    p: &Pricing,
    plan_id: &str,
    billing: Billing,
    cause: Cause,
    now: i64,
    old_period_end: Option<i64>,
    active_benefits: &[String],
) -> Option<Renewal> {
    let plan = p.plan(plan_id)?;
    let start = match cause {
        // The next month starts where the last one ended, so months do not drift.
        Cause::YearlyMonth => old_period_end.unwrap_or(now).min(now),
        _ => now,
    };
    let months = rollover_months(p, active_benefits);
    let mut carry = (months > 0).then(|| add_months(old_period_end.unwrap_or(now), months));
    if cause == Cause::ChangePlan
        && let Some(end) = old_period_end
        && end > now
    {
        // Unused credits of the old plan last until the end of the period they were paid for.
        carry = Some(carry.map_or(end, |c| c.max(end)));
    }
    let perk = perks(p, plan, billing);
    Some(Renewal {
        period_start: start,
        period_end: add_months(start, 1),
        credits: plan.credits_month.mc()
            + plan.credits_month.mc() * credits_bonus_percent(p, plan_id, active_benefits) / 100,
        carry_until: carry,
        pulls: perk.pulls,
        slots: perk.slots,
    })
}

/// End of what has been paid for, from the start of the first period.
pub fn paid_until(start: i64, billing: Billing) -> i64 {
    add_months(start, billing.months())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnchain_shared_core::time::{parse_rfc3339, rfc3339};

    fn t(s: &str) -> i64 {
        parse_rfc3339(s).unwrap_or(0)
    }

    #[test]
    fn month_bounds_cover_the_calendar_month() {
        let (s, e) = month_bounds(t("2026-12-05T10:00:00Z"));
        assert_eq!(
            (rfc3339(s).as_str(), rfc3339(e).as_str()),
            ("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z")
        );
        let (s, e) = month_bounds(t("2028-02-29T23:59:59Z"));
        assert_eq!(
            (rfc3339(s).as_str(), rfc3339(e).as_str()),
            ("2028-02-01T00:00:00Z", "2028-03-01T00:00:00Z")
        );
    }

    #[test]
    fn subscribe_grants_a_month() {
        let p = Pricing::get();
        let now = t("2026-12-05T00:00:00Z");
        let r = renewal(p, "pro", Billing::Month, Cause::Subscribe, now, None, &[]).unwrap();
        assert_eq!(rfc3339(r.period_end), "2027-01-05T00:00:00Z");
        assert_eq!(
            (r.credits, r.pulls, r.slots, r.carry_until),
            (20_000_000, 3, 3, None)
        );
        let y = renewal(p, "pro", Billing::Year, Cause::Subscribe, now, None, &[]).unwrap();
        assert_eq!(
            (y.pulls, y.slots),
            (6, 4),
            "yearly plans get +1 slot and 2x draws every month"
        );
    }

    #[test]
    fn credits_bonus_adds_five_percent_to_every_grant() {
        let p = Pricing::get();
        let now = t("2027-01-05T00:00:00Z");
        let on = ["credits_bonus_5".to_string()];
        for (plan, base) in [
            ("lite", 3_000_000),
            ("pro", 20_000_000),
            ("max", 100_000_000),
        ] {
            let off = renewal(p, plan, Billing::Month, Cause::Renew, now, None, &[]).unwrap();
            let with = renewal(p, plan, Billing::Month, Cause::Renew, now, None, &on).unwrap();
            assert_eq!(off.credits, base);
            assert_eq!(with.credits, base + base / 20, "{plan}");
            let y = renewal(
                p,
                plan,
                Billing::Year,
                Cause::YearlyMonth,
                now,
                Some(now),
                &on,
            )
            .unwrap();
            assert_eq!(y.credits, with.credits, "yearly months get the bonus too");
        }
        assert_eq!(credits_bonus_percent(p, "lite", &on), 5);
        assert_eq!(credits_bonus_percent(p, "lite", &["rollover_3m".into()]), 0);
        assert_eq!(credits_bonus_percent(p, "nope", &on), 0);
    }

    #[test]
    fn rollover_benefit_keeps_credits_for_three_months() {
        let p = Pricing::get();
        let now = t("2027-01-05T00:00:00Z");
        let old_end = t("2027-01-05T00:00:00Z");
        let r = renewal(
            p,
            "lite",
            Billing::Month,
            Cause::Renew,
            now,
            Some(old_end),
            &["rollover_3m".into()],
        )
        .unwrap();
        assert_eq!(
            r.carry_until.map(rfc3339).as_deref(),
            Some("2027-04-05T00:00:00Z")
        );
        let none = renewal(
            p,
            "lite",
            Billing::Month,
            Cause::Renew,
            now,
            Some(old_end),
            &[],
        )
        .unwrap();
        assert_eq!(none.carry_until, None);
    }

    #[test]
    fn plan_change_keeps_old_credits_until_the_paid_period_ends() {
        let p = Pricing::get();
        let now = t("2027-01-10T00:00:00Z");
        let end = t("2027-02-05T00:00:00Z");
        let r = renewal(
            p,
            "max",
            Billing::Month,
            Cause::ChangePlan,
            now,
            Some(end),
            &[],
        )
        .unwrap();
        assert_eq!(r.carry_until, Some(end));
        assert_eq!(r.period_start, now);
        let both = renewal(
            p,
            "max",
            Billing::Month,
            Cause::ChangePlan,
            now,
            Some(end),
            &["rollover_3m".into()],
        )
        .unwrap();
        assert_eq!(
            both.carry_until.map(rfc3339).as_deref(),
            Some("2027-05-05T00:00:00Z")
        );
    }

    #[test]
    fn yearly_months_do_not_drift() {
        let p = Pricing::get();
        let end = t("2027-01-31T00:00:00Z");
        let r = renewal(
            p,
            "lite",
            Billing::Year,
            Cause::YearlyMonth,
            end + 3_600_000,
            Some(end),
            &[],
        )
        .unwrap();
        assert_eq!(r.period_start, end);
        assert_eq!(rfc3339(r.period_end), "2027-02-28T00:00:00Z");
        assert_eq!(
            rfc3339(paid_until(t("2026-12-05T00:00:00Z"), Billing::Year)),
            "2027-12-05T00:00:00Z"
        );
    }
}
