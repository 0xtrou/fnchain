//! Exact decimal formatting of integers. No floats.

use alloy_primitives::U256;

/// `value / 10^decimals` as a decimal string, trailing zeros removed.
pub fn format_units(value: U256, decimals: usize) -> String {
    format_units_str(&value.to_string(), decimals)
}

/// Same as [`format_units`] for a decimal digit string.
pub fn format_units_str(digits: &str, decimals: usize) -> String {
    let padded = if digits.len() <= decimals {
        format!("{}{digits}", "0".repeat(decimals + 1 - digits.len()))
    } else {
        digits.to_string()
    };
    let (int, frac) = padded.split_at(padded.len() - decimals);
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        int.to_string()
    } else {
        format!("{int}.{frac}")
    }
}

/// `num / den` as a decimal string with exactly `places` decimals, rounded
/// half up. `den` must be non-zero.
pub fn ratio_fixed(num: U256, den: U256, places: usize) -> String {
    if den.is_zero() {
        return "0".into();
    }
    let scale = U256::from(10).pow(U256::from(places));
    let scaled = num.saturating_mul(scale);
    let q = scaled / den;
    let r = scaled % den;
    let q = if r.saturating_mul(U256::from(2)) >= den {
        q + U256::from(1)
    } else {
        q
    };
    let s = q.to_string();
    if places == 0 {
        return s;
    }
    let padded = if s.len() <= places {
        format!("{}{s}", "0".repeat(places + 1 - s.len()))
    } else {
        s
    };
    let (int, frac) = padded.split_at(padded.len() - places);
    format!("{int}.{frac}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_exactly() {
        assert_eq!(format_units_str("1000000000000000000", 18), "1");
        assert_eq!(format_units_str("1500000000000000000", 18), "1.5");
        assert_eq!(format_units_str("1", 18), "0.000000000000000001");
        assert_eq!(format_units_str("0", 18), "0");
        assert_eq!(format_units_str("123", 0), "123");
        assert_eq!(ratio_fixed(U256::from(1), U256::from(3), 4), "0.3333");
        assert_eq!(ratio_fixed(U256::from(2), U256::from(3), 4), "0.6667");
        assert_eq!(ratio_fixed(U256::from(5), U256::from(2), 0), "3");
        assert_eq!(ratio_fixed(U256::from(10), U256::from(4), 2), "2.50");
    }
}
