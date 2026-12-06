//! Limits, keys and the decisions the jobs Worker makes. Pure, so they are tested here.

use snapfzz_shared_core::pricing::{BenefitEffect, Pricing};

pub const RESULT_TTL_MS: i64 = 7 * 86_400_000;
pub const UPLOAD_TTL_MS: i64 = 86_400_000;
/// A reservation is held this long for a job (the DO alarm frees it after that).
pub const HOLD_MS: i64 = snapfzz_gateway_core::JOB_HOLD_MS;
/// A `running` job not touched for this long is taken over by a redelivery.
pub const STALE_RUNNING_MS: i64 = 20 * 60_000;
pub const MAX_ATTEMPTS: i64 = 3;
pub const MAX_ACTIVE_PER_ACCOUNT: i64 = 50;
pub const MAX_UPLOAD_BYTES: u64 = 64 * 1024 * 1024;
/// A standard job waits this long before it is looked at, so that priority jobs sent in the meantime run first.
pub const STANDARD_DELAY_S: u32 = 3;
/// A standard job gives way to waiting priority jobs for this long, and tries again.
pub const YIELD_DELAY_S: u32 = 10;

pub const QUEUE_STANDARD: &str = "snapfzz-jobs";
pub const QUEUE_PRIORITY: &str = "snapfzz-jobs-priority";

/// `Idempotency-Key`: 1 to 64 of letters, digits, `-`, `_`, `.`.
pub fn idempotency_key_valid(k: &str) -> bool {
    (1..=64).contains(&k.len())
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

pub fn result_key(account_id: &str, job_id: &str, ext: &str) -> String {
    format!("results/{account_id}/{job_id}.{ext}")
}

pub fn upload_key(account_id: &str, upload_id: &str) -> String {
    format!("uploads/{account_id}/{upload_id}")
}

/// Seconds a failed attempt waits before the next one.
pub fn retry_delay_s(attempt: i64) -> u32 {
    (15 * attempt.clamp(1, 4) as u32).min(60)
}

/// The row limit of the monthly free call behind `free_ref`
/// (`monthly:<benefit>:<period>`, made by billing), or `None` when the
/// reservation is not such a call or its benefit has no limit.
pub fn free_call_limit(pricing: &Pricing, free_ref: Option<&str>) -> Option<i64> {
    let rest = free_ref?.strip_prefix("monthly:")?;
    let id = rest.rsplit_once(':').map_or(rest, |(id, _)| id);
    match &pricing.benefit(id)?.effect {
        BenefitEffect::MonthlyFreeCalls { max_rows, .. } => *max_rows,
        _ => None,
    }
}

/// A monthly free call covers a job only up to its row limit. A bigger job is
/// charged in credits instead, so the free call stays for a smaller one.
pub fn needs_paid_rerun(pricing: &Pricing, free_ref: Option<&str>, units: i64) -> bool {
    free_call_limit(pricing, free_ref).is_some_and(|max| units > max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idempotency_keys() {
        assert!(idempotency_key_valid("a-B_9.x"));
        assert!(!idempotency_key_valid(""));
        assert!(!idempotency_key_valid(&"a".repeat(65)));
        assert!(!idempotency_key_valid("a b"));
        assert!(!idempotency_key_valid("a/b"));
    }

    #[test]
    fn keys_are_scoped_by_account() {
        assert_eq!(
            result_key("acc_1", "job_x", "json"),
            "results/acc_1/job_x.json"
        );
        assert_eq!(upload_key("acc_1", "upl_x"), "uploads/acc_1/upl_x");
    }

    #[test]
    fn the_monthly_merkle_call_has_a_row_limit_the_draw_reward_does_not() {
        let p = Pricing::get();
        let monthly = Some("monthly:merkle_monthly:1700000000000");
        assert_eq!(free_call_limit(p, monthly), Some(200_000));
        assert!(!needs_paid_rerun(p, monthly, 200_000));
        assert!(needs_paid_rerun(p, monthly, 200_001));
        // `merkle_1` from a draw is a plain free grant: any size.
        assert!(!needs_paid_rerun(p, Some("draw:abc"), 500_000));
        assert!(!needs_paid_rerun(p, None, 500_000));
    }

    #[test]
    fn retries_back_off() {
        assert_eq!(retry_delay_s(1), 15);
        assert_eq!(retry_delay_s(2), 30);
        assert_eq!(retry_delay_s(9), 60);
    }
}
