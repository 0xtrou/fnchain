//! Number text for images. Amounts arrive as decimal strings and are grouped
//! as text, never parsed into floats (money is not a float, CLAUDE.md rule 6).

/// A plain decimal string: optional sign, digits, optional fraction.
pub fn is_decimal(s: &str) -> bool {
    let body = s.strip_prefix(['-', '+']).unwrap_or(s);
    let (int, frac) = body.split_once('.').unwrap_or((body, "0"));
    !int.is_empty()
        && !frac.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && frac.bytes().all(|b| b.is_ascii_digit())
}

/// `-1234567.5` -> `-1,234,567.5`. The sign is kept, a leading `+` is kept.
/// `s` must pass [`is_decimal`].
pub fn group(s: &str) -> String {
    let (sign, body) = match s.as_bytes().first() {
        Some(b'-') => ("-", &s[1..]),
        Some(b'+') => ("+", &s[1..]),
        _ => ("", s),
    };
    let (int, frac) = match body.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (body, None),
    };
    let mut out = String::from(sign);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    out
}

/// Cut the fraction to `dp` places (no rounding: the text is what the caller sent).
pub fn truncate_frac(s: &str, dp: usize) -> String {
    match s.split_once('.') {
        Some((i, f)) if f.len() > dp => {
            if dp == 0 {
                i.to_string()
            } else {
                format!("{i}.{}", &f[..dp])
            }
        }
        _ => s.to_string(),
    }
}

/// `0x1a2b…9f0e`: first `head` and last `tail` characters of a long id.
pub fn short(s: &str, head: usize, tail: usize) -> String {
    let n = s.chars().count();
    if n <= head + tail + 1 {
        return s.to_string();
    }
    let a: String = s.chars().take(head).collect();
    let b: String = s.chars().skip(n - tail).collect();
    format!("{a}\u{2026}{b}")
}

/// Cut text to `max` characters with an ellipsis.
pub fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{}\u{2026}", cut.trim_end())
}

/// Fixed decimals from a float, for axis labels (layout numbers, not money).
pub fn fixed(v: f64, dp: usize) -> String {
    let s = format!("{v:.dp$}");
    if s.starts_with('-') && s[1..].bytes().all(|b| b == b'0' || b == b'.') {
        s[1..].to_string()
    } else {
        s
    }
}

/// Grouped fixed decimals from a float: `1234.5` -> `1,234.50`.
pub fn fixed_grouped(v: f64, dp: usize) -> String {
    group(&fixed(v, dp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouping() {
        assert_eq!(group("1234567.5"), "1,234,567.5");
        assert_eq!(group("-999"), "-999");
        assert_eq!(group("+1000"), "+1,000");
        assert_eq!(group("0.001"), "0.001");
    }

    #[test]
    fn decimals() {
        for ok in ["0", "12.50", "-3", "+0.1"] {
            assert!(is_decimal(ok), "{ok}");
        }
        for bad in ["", "-", ".5", "1.", "1e5", "0x10", "1,000", "1.2.3", "NaN"] {
            assert!(!is_decimal(bad), "{bad}");
        }
    }

    #[test]
    fn shortening() {
        assert_eq!(short("0x1a2b3c4d5e6f7a8b9c0d", 6, 4), "0x1a2b\u{2026}9c0d");
        assert_eq!(short("abc", 6, 4), "abc");
        assert_eq!(clip("Orbit Protocol Token", 8), "Orbit P\u{2026}");
        assert_eq!(fixed(-0.0004, 2), "0.00");
        assert_eq!(fixed_grouped(1234.5, 2), "1,234.50");
        assert_eq!(truncate_frac("1.23456", 2), "1.23");
    }
}
