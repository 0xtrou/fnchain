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

/// Cache key for `GET /v1/status`: the URL without its query string or fragment.
/// The view takes no parameters, so `?x=1`, `?x=2`, ... must all hit one entry;
/// keyed on the full URL they each missed and cost a round of D1 reads.
pub fn cache_key(url: &str) -> String {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    url[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::cache_key;

    #[test]
    fn query_strings_share_one_cache_entry() {
        let k = "https://status.snapfzz.com/v1/status";
        assert_eq!(cache_key(k), k);
        assert_eq!(cache_key(&format!("{k}?cb=1")), k);
        assert_eq!(cache_key(&format!("{k}?cb=2&x=y#f")), k);
        assert_eq!(cache_key(&format!("{k}#f")), k);
    }
}
