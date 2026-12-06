//! Numbers in requests: a decimal string or a JSON number. Money stays a string
//! (CLAUDE.md rule 6). Floats exist only inside a renderer, for layout.

use crate::errors::INVALID_DECIMAL;
use schemars::JsonSchema;
use serde::Deserialize;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_render::fmt::is_decimal;

/// A decimal string such as `"142.30"`, or a JSON number.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Num {
    Text(String),
    Int(i64),
    Float(f64),
}

impl Num {
    /// The plain decimal text, at most 18 decimals.
    pub fn text(&self, field: &str) -> Result<String, ApiError> {
        let s = match self {
            Num::Text(s) => s.trim().to_string(),
            Num::Int(i) => i.to_string(),
            Num::Float(f) if f.is_finite() => format!("{f}"),
            Num::Float(_) => return Err(bad(field)),
        };
        let frac_ok = s.split_once('.').is_none_or(|(_, f)| f.len() <= 18);
        if is_decimal(&s) && frac_ok && !s.contains('e') {
            Ok(s)
        } else {
            Err(bad(field))
        }
    }

    /// The value as a float, for layout only.
    pub fn f64(&self, field: &str) -> Result<f64, ApiError> {
        self.text(field)?.parse().map_err(|_| bad(field))
    }
}

pub fn bad(field: &str) -> ApiError {
    ApiError::new(
        &INVALID_DECIMAL,
        format!("{field} must be a plain decimal such as \"142.30\"."),
    )
    .with_field(field)
}

/// A decimal as an integer scaled by 10^18, so ratios can be computed exactly.
pub fn scaled(text: &str) -> Option<i128> {
    let (sign, body) = match text.as_bytes().first()? {
        b'-' => (-1i128, &text[1..]),
        b'+' => (1, &text[1..]),
        _ => (1, text),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if int.len() > 18 || frac.len() > 18 {
        return None;
    }
    let whole: i128 = int.parse().ok()?;
    let mut frac_v: i128 = if frac.is_empty() {
        0
    } else {
        frac.parse().ok()?
    };
    for _ in frac.len()..18 {
        frac_v *= 10;
    }
    Some(sign * (whole * 1_000_000_000_000_000_000 + frac_v))
}

/// `part / whole * 100` rounded half away from zero to 2 decimals, as text such as `128.40`.
pub fn percent_2dp(part: i128, whole: i128) -> Option<String> {
    if whole == 0 {
        return None;
    }
    // part * 10_000 / whole, in hundredths of a percent.
    let num = part.checked_mul(10_000)?;
    let q = num / whole;
    let r = num % whole;
    let q = if r.abs() * 2 >= whole.abs() {
        q + if (num < 0) != (whole < 0) { -1 } else { 1 }
    } else {
        q
    };
    let sign = if q < 0 { "-" } else { "" };
    let a = q.abs();
    Some(format!("{sign}{}.{:02}", a / 100, a % 100))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_float() {
        assert_eq!(Num::Text("142.30".into()).text("p").unwrap(), "142.30");
        assert_eq!(Num::Int(5).text("p").unwrap(), "5");
        assert_eq!(Num::Float(0.25).text("p").unwrap(), "0.25");
        for bad in ["", "1e5", "0x1", "1,5", "abc", "1.1234567890123456789"] {
            assert!(Num::Text(bad.into()).text("p").is_err(), "{bad}");
        }
        assert!(Num::Float(f64::NAN).text("p").is_err());
    }

    #[test]
    fn scaled_and_percent() {
        assert_eq!(scaled("1.5"), Some(1_500_000_000_000_000_000));
        assert_eq!(scaled("-0.000000000000000001"), Some(-1));
        assert_eq!(
            percent_2dp(scaled("182.72").unwrap(), scaled("142.30").unwrap()).as_deref(),
            Some("128.40")
        );
        assert_eq!(percent_2dp(-1, 3).as_deref(), Some("-33.33"));
        assert_eq!(percent_2dp(1, 0), None);
    }
}
