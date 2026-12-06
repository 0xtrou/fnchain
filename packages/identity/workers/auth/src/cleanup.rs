//! Expiry cleanup for the identity tables (`identity.cleanup`, DEC-035).
//!
//! Billing's cron calls `POST /internal/cleanup` once a day. Every table here
//! gets a row per sign-in or token, so without this they grow without bound.
//! Each statement deletes at most [`BATCH`] rows through the table's expiry
//! index, and a pass repeats while a statement still finds a full batch.
//! The statements are literal so `scripts/check-sql-plans.ts` checks each one.

use serde_json::{Value, json};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_edge as edge;
use worker::{D1Database, Env};

const DAY_MS: i64 = 86_400_000;
const BATCH: i64 = 500;
/// Passes per statement. Six tables times six passes stays under the 50 queries a Workers Free
/// invocation may run; a larger backlog is finished by the next daily run.
const MAX_PASSES: usize = 6;

/// `(table, delete statement, grace in ms past the expiry)`. The grace keeps a
/// row long enough for the checks that read expired rows (a used code or a
/// rotated refresh token is still reported as such).
const SWEEPS: [(&str, &str, i64); 7] = [
    (
        "session",
        "DELETE FROM session WHERE id IN (SELECT id FROM session WHERE expires_at < ?1 LIMIT 500)",
        7 * DAY_MS,
    ),
    (
        "magic_link",
        "DELETE FROM magic_link WHERE hash IN (SELECT hash FROM magic_link WHERE expires_at < ?1 LIMIT 500)",
        DAY_MS,
    ),
    (
        "oauth_code",
        "DELETE FROM oauth_code WHERE hash IN (SELECT hash FROM oauth_code WHERE expires_at < ?1 LIMIT 500)",
        DAY_MS,
    ),
    (
        "device_auth",
        "DELETE FROM device_auth WHERE device_hash IN (SELECT device_hash FROM device_auth WHERE expires_at < ?1 LIMIT 500)",
        DAY_MS,
    ),
    (
        "oauth_token",
        "DELETE FROM oauth_token WHERE id IN (SELECT id FROM oauth_token WHERE refresh_expires_at < ?1 LIMIT 500)",
        7 * DAY_MS,
    ),
    (
        "passkey_challenge",
        "DELETE FROM passkey_challenge WHERE challenge IN (SELECT challenge FROM passkey_challenge WHERE expires_at < ?1 LIMIT 500)",
        3_600_000,
    ),
    (
        "social_state",
        "DELETE FROM social_state WHERE hash IN (SELECT hash FROM social_state WHERE expires_at < ?1 LIMIT 500)",
        3_600_000,
    ),
];

async fn sweep(db: &D1Database, sql: &str, grace: i64, now: i64) -> Result<i64, ApiError> {
    let mut total = 0;
    for _ in 0..MAX_PASSES {
        let n = edge::d1::run(db, sql, &[(now - grace).into()]).await?;
        total += n;
        if n < BATCH {
            break;
        }
    }
    Ok(total)
}

/// Delete expired rows; the answer is the count per table.
pub async fn run(env: &Env) -> Result<Value, ApiError> {
    let db = env.d1("CORE").map_err(edge::internal("d1 binding CORE"))?;
    let now = edge::now_ms();
    let mut out = serde_json::Map::new();
    for (table, sql, grace) in SWEEPS {
        out.insert(table.to_string(), json!(sweep(&db, sql, grace, now).await?));
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_statement_is_a_bounded_delete_of_its_own_table() {
        for (table, sql, grace) in SWEEPS {
            assert!(
                sql.starts_with(&format!("DELETE FROM {table} WHERE ")),
                "{table}"
            );
            assert!(sql.ends_with(&format!("LIMIT {BATCH})")), "{table}");
            assert!(sql.contains("< ?1"), "{table}");
            assert!(grace >= 3_600_000, "{table}");
        }
    }
}
