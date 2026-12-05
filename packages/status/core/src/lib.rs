//! The status domain (ADR-030): every minute one probe run checks each
//! user-facing component over its public URL. This crate holds the pure part:
//! which components exist, how one answer is classified, how runs roll up into
//! hours and days, when an incident opens and closes, and the public view
//! served at `GET /v1/status`. The Worker only fetches, stores and serves.

pub mod check;
pub mod component;
pub mod hist;
pub mod tally;
pub mod view;

/// The `domain` field of every log line from this package.
pub const DOMAIN: &str = "status";

/// One probe run per minute.
pub const MINUTE_MS: i64 = 60_000;
pub const HOUR_MS: i64 = 3_600_000;
pub const DAY_MS: i64 = 86_400_000;

/// Minute rows and hour rows are kept this long, then deleted. Day rows are kept.
pub const KEEP_DETAIL_DAYS: i64 = 7;

/// Days of daily bars in the view.
pub const BAR_DAYS: i64 = 90;

/// The start of the minute, hour or day that contains `ms`.
pub fn floor(ms: i64, unit: i64) -> i64 {
    ms.div_euclid(unit) * unit
}
