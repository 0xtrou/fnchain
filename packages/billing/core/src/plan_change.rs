//! Plan changes on an existing subscription (ADR-049). Pure arithmetic; the
//! Worker calls Polar's subscription update and applies the result
//! (`workers/billing/src/plan_change.rs`).
//!
//! - An upgrade (a higher price for the same period, or monthly to yearly)
//!   applies now. Polar charges the prorated difference at once
//!   (`proration_behavior: invoice`) and the account gets the extra plan
//!   credits for the rest of the period, by the same fraction.
//! - A downgrade (a lower price, or yearly to monthly) waits for the next
//!   cycle (`proration_behavior: next_period`). Nothing is charged or refunded.
//!
//! Polar prorates per second (docs `features/subscriptions/proration`): with
//! `S` of `T` seconds left, the order has a line `new * S / T` and a line
//! `-old * S / T`, each rounded to the cent. Monthly to yearly restarts the
//! period: the new line is the full yearly price (measured on the sandbox,
//! MEM-053).

use crate::quote::{Billing, renewal_floor_cents};
use snapfzz_shared_core::pricing::Pricing;

/// How far a charge may be from our own figure: one cent for each order line,
/// for Polar's rounding and the seconds between our clock and Polar's.
pub const CENTS_PER_LINE: i64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Applies now; the prorated difference is charged now.
    Upgrade,
    /// Applies at the next cycle; nothing is charged now.
    Downgrade,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Upgrade => "upgrade",
            Direction::Downgrade => "downgrade",
        }
    }
}

/// The price of one billing period of a plan, in USD cents, as the Polar
/// product charges it: the monthly list price, or the yearly price less the
/// standard annual discount. `None` for an unknown plan.
pub fn period_price_cents(p: &Pricing, plan_id: &str, billing: Billing) -> Option<i64> {
    renewal_floor_cents(p, plan_id, billing, None)
}

/// Whether moving from one plan and period to another is an upgrade or a
/// downgrade. A longer period is an upgrade and a shorter one a downgrade,
/// whatever the prices; with the same period the price decides. `None` when
/// nothing changes or a plan is unknown.
pub fn direction(p: &Pricing, from: (&str, Billing), to: (&str, Billing)) -> Option<Direction> {
    if from == to {
        return None;
    }
    let old = period_price_cents(p, from.0, from.1)?;
    let new = period_price_cents(p, to.0, to.1)?;
    Some(match (from.1, to.1) {
        (Billing::Month, Billing::Year) => Direction::Upgrade,
        (Billing::Year, Billing::Month) => Direction::Downgrade,
        _ if new >= old => Direction::Upgrade,
        _ => Direction::Downgrade,
    })
}

/// A time window `[start, end)` in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub start: i64,
    pub end: i64,
}

impl Window {
    /// Milliseconds left at `at` and the length, with `at` held inside the window.
    fn left(self, at: i64) -> (i64, i64) {
        let len = (self.end - self.start).max(0);
        (
            (self.end - at.clamp(self.start, self.end)).clamp(0, len),
            len,
        )
    }
}

/// `amount * s / t` rounded to the nearest cent, halves up.
fn share_rounded(amount: i64, s: i64, t: i64) -> i64 {
    if t <= 0 {
        return 0;
    }
    let n = i128::from(amount) * i128::from(s) * 2 + i128::from(t);
    i64::try_from(n / (2 * i128::from(t))).unwrap_or(0)
}

/// `amount * s / t` rounded down.
fn share_floor(amount: i64, s: i64, t: i64) -> i64 {
    if t <= 0 || amount <= 0 {
        return 0;
    }
    i64::try_from(i128::from(amount) * i128::from(s) / i128::from(t)).unwrap_or(0)
}

/// What an upgrade costs now and what it grants for the current period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpgradeQuote {
    /// What Polar should charge now, before tax, in USD cents.
    pub charge_cents: i64,
    /// The new plan's line, in cents.
    pub new_line_cents: i64,
    /// The credit for the unused part of the old plan, in cents (positive).
    pub old_credit_cents: i64,
    /// Order lines Polar writes: one for the new plan, one for the old.
    pub lines: i64,
    /// Extra plan credits for the rest of the current credit period, millicredits.
    pub extra_credits: i64,
    /// Monthly to yearly: Polar starts a new yearly period now, and the
    /// account starts a new credit period with the new plan's credits.
    pub resets_period: bool,
}

impl UpgradeQuote {
    /// Whether a charge is the quoted one, within one cent per line.
    pub fn matches(&self, paid_cents: i64) -> bool {
        (paid_cents - self.charge_cents).abs() <= self.lines * CENTS_PER_LINE
    }
}

/// Quote an upgrade at `at`.
///
/// `billing_period` is Polar's current billing period (a month or a year).
/// `credit_month` is the account's current credit period, which is always a
/// month (`period.rs`). For a monthly plan the two are the same period and the
/// credits use exactly the fraction of the money. For a yearly plan the money
/// covers the rest of the year: the months after this one get the new plan's
/// credits at each monthly renewal, so this month gets its own remaining share.
pub fn upgrade_quote(
    p: &Pricing,
    from: (&str, Billing),
    to: (&str, Billing),
    billing_period: Window,
    credit_month: Window,
    at: i64,
) -> Option<UpgradeQuote> {
    if direction(p, from, to)? != Direction::Upgrade {
        return None;
    }
    let old = period_price_cents(p, from.0, from.1)?;
    let new = period_price_cents(p, to.0, to.1)?;
    let (s, t) = billing_period.left(at);
    let old_credit_cents = share_rounded(old, s, t);
    let resets_period = from.1 != to.1;
    let new_line_cents = if resets_period {
        new
    } else {
        share_rounded(new, s, t)
    };
    let extra_credits = if resets_period {
        0
    } else {
        let old_c = p.plan(from.0)?.credits_month.mc();
        let new_c = p.plan(to.0)?.credits_month.mc();
        let (cs, ct) = match from.1 {
            Billing::Month => (s, t),
            Billing::Year => credit_month.left(at),
        };
        share_floor(new_c - old_c, cs, ct)
    };
    Some(UpgradeQuote {
        charge_cents: new_line_cents - old_credit_cents,
        new_line_cents,
        old_credit_cents,
        lines: 2,
        extra_credits,
        resets_period,
    })
}

/// Credits to take back when `refunded` cents of a plan change order that
/// charged `paid` cents and granted `credits` are refunded. The same rule as a
/// top-up refund: a full refund takes back all of them, a partial refund its
/// share, rounded down.
pub fn claw_share(credits: i64, paid: i64, refunded: i64) -> i64 {
    crate::refund::claw_credits(credits, paid, refunded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use snapfzz_shared_core::time::{add_months, parse_rfc3339};

    const HOUR: i64 = 3_600_000;

    fn p() -> &'static Pricing {
        Pricing::get()
    }
    fn t(s: &str) -> i64 {
        parse_rfc3339(s).unwrap_or(0)
    }
    fn month(start: &str) -> Window {
        let s = t(start);
        Window {
            start: s,
            end: add_months(s, 1),
        }
    }

    #[test]
    fn direction_follows_period_then_price() {
        use Billing::*;
        let d = |a, b| direction(p(), a, b);
        assert_eq!(d(("lite", Month), ("pro", Month)), Some(Direction::Upgrade));
        assert_eq!(
            d(("max", Month), ("lite", Month)),
            Some(Direction::Downgrade)
        );
        // A longer period is an upgrade even to a cheaper plan, and the reverse.
        assert_eq!(d(("max", Month), ("lite", Year)), Some(Direction::Upgrade));
        assert_eq!(
            d(("lite", Year), ("max", Month)),
            Some(Direction::Downgrade)
        );
        assert_eq!(d(("pro", Year), ("max", Year)), Some(Direction::Upgrade));
        assert_eq!(d(("pro", Month), ("pro", Month)), None);
        assert_eq!(d(("pro", Month), ("gold", Month)), None);
    }

    #[test]
    fn period_prices_match_the_polar_products() {
        // MEM-047: LITE 2900 / 27840, PRO 14900 / 143040, MAX 59900 / 575040.
        let pp = |id, b| period_price_cents(p(), id, b);
        assert_eq!(pp("lite", Billing::Month), Some(2900));
        assert_eq!(pp("lite", Billing::Year), Some(27840));
        assert_eq!(pp("pro", Billing::Year), Some(143040));
        assert_eq!(pp("max", Billing::Year), Some(575040));
    }

    #[test]
    fn mid_period_upgrade_charges_and_grants_the_same_fraction() {
        // A 30-day month, 15 days left: half of every figure.
        let w = month("2026-11-01T00:00:00Z");
        let at = t("2026-11-16T00:00:00Z");
        let q = upgrade_quote(
            p(),
            ("lite", Billing::Month),
            ("pro", Billing::Month),
            w,
            w,
            at,
        )
        .unwrap();
        assert_eq!((q.new_line_cents, q.old_credit_cents), (7450, 1450));
        assert_eq!(q.charge_cents, 6000);
        // (20,000 - 3,000) credits * 1/2, in millicredits.
        assert_eq!(q.extra_credits, 8_500_000);
        assert!(!q.resets_period);
    }

    #[test]
    fn first_hour_is_almost_the_whole_difference() {
        let w = month("2026-12-07T03:13:55Z");
        let q = upgrade_quote(
            p(),
            ("lite", Billing::Month),
            ("pro", Billing::Month),
            w,
            w,
            w.start + 7_000,
        )
        .unwrap();
        // Measured on the sandbox 7 s after the start: 14900 - 2900 = 12000.
        assert_eq!(q.charge_cents, 12000);
        assert!(q.extra_credits > 16_999_000 && q.extra_credits < 17_000_000);
        // Exactly at the start it is the whole difference.
        let q0 = upgrade_quote(
            p(),
            ("lite", Billing::Month),
            ("pro", Billing::Month),
            w,
            w,
            w.start,
        )
        .unwrap();
        assert_eq!((q0.charge_cents, q0.extra_credits), (12000, 17_000_000));
    }

    #[test]
    fn last_hour_is_a_few_cents_and_after_the_end_nothing() {
        let w = month("2026-11-01T00:00:00Z"); // 30 days = 720 hours
        let q = upgrade_quote(
            p(),
            ("pro", Billing::Month),
            ("max", Billing::Month),
            w,
            w,
            w.end - HOUR,
        )
        .unwrap();
        // 59900/720 = 83.19 -> 83, 14900/720 = 20.69 -> 21.
        assert_eq!(
            (q.new_line_cents, q.old_credit_cents, q.charge_cents),
            (83, 21, 62)
        );
        // 80,000 credits / 720 = 111.111 credits, rounded down in millicredits.
        assert_eq!(q.extra_credits, 111_111);
        let late = upgrade_quote(
            p(),
            ("pro", Billing::Month),
            ("max", Billing::Month),
            w,
            w,
            w.end + HOUR,
        )
        .unwrap();
        assert_eq!((late.charge_cents, late.extra_credits), (0, 0));
    }

    #[test]
    fn yearly_upgrade_charges_the_year_and_grants_this_month() {
        let year = Window {
            start: t("2026-01-01T00:00:00Z"),
            end: t("2027-01-01T00:00:00Z"),
        };
        let this_month = month("2026-07-01T00:00:00Z");
        let at = t("2026-07-16T12:00:00Z"); // 168.5 of 365 days left; 15.5 of 31 days left
        let q = upgrade_quote(
            p(),
            ("lite", Billing::Year),
            ("pro", Billing::Year),
            year,
            this_month,
            at,
        )
        .unwrap();
        let (s, len) = (year.end - at, year.end - year.start);
        assert_eq!(q.new_line_cents, share_rounded(143040, s, len));
        assert_eq!(q.old_credit_cents, share_rounded(27840, s, len));
        // 143040 * 168.5 / 365 = 66033.53 -> 66034; 27840 * 168.5 / 365 = 12852.16 -> 12852.
        assert_eq!(
            (q.new_line_cents, q.old_credit_cents, q.charge_cents),
            (66034, 12852, 53182)
        );
        // Credits: half of this month's difference (15.5 of 31 days).
        assert_eq!(q.extra_credits, 8_500_000);
    }

    #[test]
    fn monthly_to_yearly_restarts_the_period() {
        // Sandbox: PRO monthly right after the upgrade, then PRO yearly:
        // +143040 for the new year, -14900 for the unused month = 128140.
        let w = month("2026-12-07T03:13:55Z");
        let q = upgrade_quote(
            p(),
            ("pro", Billing::Month),
            ("pro", Billing::Year),
            w,
            w,
            w.start + 18_000,
        )
        .unwrap();
        assert_eq!(q.charge_cents, 128140);
        assert!(q.resets_period);
        assert_eq!(q.extra_credits, 0);
    }

    #[test]
    fn rounding_is_half_up_per_line_and_credits_round_down() {
        assert_eq!(share_rounded(1, 1, 2), 1);
        assert_eq!(share_rounded(3, 1, 2), 2);
        assert_eq!(share_rounded(2900, 1, 3), 967);
        assert_eq!(share_floor(1000, 1, 3), 333);
        assert_eq!(share_floor(1000, 0, 3), 0);
        assert_eq!(share_floor(-5, 1, 1), 0);
        assert_eq!(share_rounded(i64::MAX / 4, 1, 1), i64::MAX / 4);
    }

    #[test]
    fn a_charge_off_by_more_than_a_cent_per_line_is_a_mismatch() {
        let w = month("2026-11-01T00:00:00Z");
        let q = upgrade_quote(
            p(),
            ("lite", Billing::Month),
            ("pro", Billing::Month),
            w,
            w,
            t("2026-11-16T00:00:00Z"),
        )
        .unwrap();
        assert!(q.matches(6000));
        assert!(q.matches(6002) && q.matches(5998));
        assert!(!q.matches(6003) && !q.matches(5997));
        assert!(!q.matches(0));
    }

    #[test]
    fn a_downgrade_has_no_upgrade_quote() {
        let w = month("2026-11-01T00:00:00Z");
        assert!(
            upgrade_quote(
                p(),
                ("max", Billing::Month),
                ("lite", Billing::Month),
                w,
                w,
                w.start
            )
            .is_none()
        );
    }

    #[test]
    fn a_partial_refund_takes_back_its_share() {
        assert_eq!(claw_share(8_500_000, 6000, 6000), 8_500_000);
        assert_eq!(claw_share(8_500_000, 6000, 3000), 4_250_000);
        assert_eq!(claw_share(8_500_000, 6000, 1), 1416);
    }
}
