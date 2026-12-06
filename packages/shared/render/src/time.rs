//! Calendar text from Unix milliseconds, UTC, with no clock and no library.

/// (year, month, day, hour, minute) of a Unix time in milliseconds.
pub fn civil(ms: i64) -> (i64, u32, u32, u32, u32) {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (rem / 3600) as u32, (rem % 3600 / 60) as u32)
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `Dec 6, 2026`.
pub fn date_long(ms: i64) -> String {
    let (y, m, d, _, _) = civil(ms);
    format!("{} {d}, {y}", MONTHS[(m - 1) as usize])
}

/// `Dec 6, 2026 · 14:02 UTC`.
pub fn date_time_utc(ms: i64) -> String {
    let (_, _, _, h, mi) = civil(ms);
    format!("{} \u{b7} {h:02}:{mi:02} UTC", date_long(ms))
}

/// `12-06`.
pub fn month_day(ms: i64) -> String {
    let (_, m, d, _, _) = civil(ms);
    format!("{m:02}-{d:02}")
}

/// `NOV 28`.
pub fn month_day_upper(ms: i64) -> String {
    let (_, m, d, _, _) = civil(ms);
    format!("{} {d:02}", MONTHS[(m - 1) as usize].to_uppercase())
}

/// `14:02`.
pub fn hour_minute(ms: i64) -> String {
    let (_, _, _, h, mi) = civil(ms);
    format!("{h:02}:{mi:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(civil(0), (1970, 1, 1, 0, 0));
        // 2026-12-06 14:02:00 UTC
        assert_eq!(civil(1_796_565_720_000), (2026, 12, 6, 14, 2));
        assert_eq!(civil(951_782_400_000), (2000, 2, 29, 0, 0));
        assert_eq!(civil(-1000), (1969, 12, 31, 23, 59));
        assert_eq!(date_long(1_796_565_720_000), "Dec 6, 2026");
        assert_eq!(
            date_time_utc(1_796_565_720_000),
            "Dec 6, 2026 \u{b7} 14:02 UTC"
        );
    }
}
