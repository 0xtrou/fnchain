//! Refunds: what a refunded payment takes back. Pure arithmetic; the Worker
//! applies it (`workers/billing/src/refund.rs`).

use crate::quote::Billing;

/// Credits to take back for `refunded` cents of a payment of `paid` cents that
/// bought `credits`. A full refund takes back all of them. Never more than
/// `credits`, never negative.
pub fn claw_credits(credits: i64, paid: i64, refunded: i64) -> i64 {
    if credits <= 0 || paid <= 0 || refunded <= 0 {
        return 0;
    }
    let r = refunded.min(paid);
    let n = i128::from(credits) * i128::from(r) / i128::from(paid);
    i64::try_from(n).unwrap_or(credits).min(credits)
}

/// The amount a refund is measured against: what we quoted, or what the
/// provider says was paid before tax when that is lower.
pub fn paid_basis(quoted: i64, net: Option<i64>) -> i64 {
    match net {
        Some(n) if n > 0 => quoted.min(n),
        _ => quoted,
    }
}

/// Whether the order paid for the period the subscription is in now: it was
/// paid within one billing period before `paid_until`. A refund of an older
/// order must not end a plan that later payments keep running.
pub fn covers_current_period(paid_at: i64, paid_until: i64, billing: Billing) -> bool {
    const DAY: i64 = 86_400_000;
    let span = match billing {
        Billing::Month => 32 * DAY,
        Billing::Year => 367 * DAY,
    };
    paid_at >= paid_until - span
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_and_partial_refunds_take_back_the_matching_share() {
        assert_eq!(claw_credits(1_000_000, 1200, 1200), 1_000_000);
        assert_eq!(claw_credits(1_000_000, 1200, 600), 500_000);
        assert_eq!(claw_credits(1_000_000, 1200, 5000), 1_000_000, "capped");
        assert_eq!(claw_credits(i64::MAX, i64::MAX, i64::MAX / 2), i64::MAX / 2);
    }

    #[test]
    fn nothing_to_take_back() {
        assert_eq!(claw_credits(0, 1200, 1200), 0);
        assert_eq!(claw_credits(1000, 0, 5), 0);
        assert_eq!(claw_credits(1000, 1200, 0), 0);
        assert_eq!(claw_credits(1000, 1200, -5), 0);
        assert_eq!(claw_credits(-5, 1200, 5), 0);
    }

    #[test]
    fn basis_is_the_lower_of_quote_and_paid() {
        assert_eq!(paid_basis(1200, Some(1000)), 1000);
        assert_eq!(paid_basis(1200, Some(1500)), 1200);
        assert_eq!(paid_basis(1200, None), 1200);
        assert_eq!(paid_basis(1200, Some(0)), 1200);
    }

    #[test]
    fn only_the_order_of_the_current_period_counts() {
        let day = 86_400_000;
        let until = 100 * day;
        assert!(covers_current_period(
            until - 10 * day,
            until,
            Billing::Month
        ));
        assert!(!covers_current_period(
            until - 60 * day,
            until,
            Billing::Month
        ));
        assert!(covers_current_period(
            until - 300 * day,
            until,
            Billing::Year
        ));
        assert!(!covers_current_period(
            until - 400 * day,
            until,
            Billing::Year
        ));
    }
}
