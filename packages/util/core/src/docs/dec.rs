//! Exact decimals for documents: an integer mantissa and a number of decimals.
//! Totals are sums and products of these, so a total is right to the last digit.

use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dec {
    pub m: i128,
    pub dp: u32,
}

const MAX_DP: u32 = 18;

fn pow10(n: u32) -> Option<i128> {
    10i128.checked_pow(n)
}

impl Dec {
    pub const ZERO: Dec = Dec { m: 0, dp: 0 };

    /// A plain decimal such as `-12.50`. At most 18 decimals and 18 integer digits.
    pub fn parse(text: &str) -> Option<Dec> {
        let (neg, body) = match text.as_bytes().first()? {
            b'-' => (true, &text[1..]),
            b'+' => (false, &text[1..]),
            _ => (false, text),
        };
        let (int, frac) = body.split_once('.').unwrap_or((body, ""));
        if body.contains('.') && frac.is_empty() {
            return None;
        }
        let digits_ok = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if int.is_empty()
            || int.len() > 18
            || frac.len() > MAX_DP as usize
            || !digits_ok(int)
            || !digits_ok(frac)
        {
            return None;
        }
        let m: i128 = format!("{int}{frac}").parse().ok()?;
        Some(Dec {
            m: if neg { -m } else { m },
            dp: frac.len() as u32,
        })
    }

    /// Whole base units with `dp` decimals: `1500000` with 6 is `1.5`.
    pub fn from_units(units: &str, dp: u32) -> Option<Dec> {
        if units.is_empty()
            || units.len() > 36
            || dp > MAX_DP
            || !units.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        Some(Dec {
            m: units.parse().ok()?,
            dp,
        })
    }

    fn to_dp(self, dp: u32) -> Option<i128> {
        self.m.checked_mul(pow10(dp.checked_sub(self.dp)?)?)
    }

    pub fn plus(self, o: Dec) -> Option<Dec> {
        let dp = self.dp.max(o.dp);
        Some(Dec {
            m: self.to_dp(dp)?.checked_add(o.to_dp(dp)?)?,
            dp,
        })
    }

    pub fn minus(self, o: Dec) -> Option<Dec> {
        self.plus(Dec {
            m: o.m.checked_neg()?,
            dp: o.dp,
        })
    }

    pub fn times(self, o: Dec) -> Option<Dec> {
        Some(Dec {
            m: self.m.checked_mul(o.m)?,
            dp: self.dp + o.dp,
        })
    }

    pub fn compare(self, o: Dec) -> Ordering {
        let dp = self.dp.max(o.dp);
        match (self.to_dp(dp), o.to_dp(dp)) {
            (Some(a), Some(b)) => a.cmp(&b),
            _ => self.m.signum().cmp(&o.m.signum()),
        }
    }

    pub fn is_negative(self) -> bool {
        self.m < 0
    }

    /// Round half away from zero to `dp` decimals.
    pub fn round(self, dp: u32) -> Option<Dec> {
        if dp >= self.dp {
            return Some(Dec {
                m: self.to_dp(dp)?,
                dp,
            });
        }
        let div = pow10(self.dp - dp)?;
        let (q, r) = (self.m / div, self.m % div);
        let up = r.abs() * 2 >= div;
        let q = if up { q + self.m.signum() } else { q };
        Some(Dec { m: q, dp })
    }

    /// Exactly `self.dp` decimals: `Dec { m: 1050, dp: 2 }` is `10.50`.
    pub fn text(self) -> String {
        let neg = self.m < 0;
        let digits = format!(
            "{:0>width$}",
            self.m.unsigned_abs(),
            width = self.dp as usize + 1
        );
        let (int, frac) = digits.split_at(digits.len() - self.dp as usize);
        let sign = if neg { "-" } else { "" };
        if self.dp == 0 {
            format!("{sign}{int}")
        } else {
            format!("{sign}{int}.{frac}")
        }
    }

    /// `text` with a comma between thousands.
    pub fn grouped(self) -> String {
        snapfzz_shared_render::fmt::group(&self.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_is_exact() {
        let a = Dec::parse("0.1").unwrap();
        let b = Dec::parse("0.2").unwrap();
        assert_eq!(a.plus(b).unwrap().text(), "0.3");
        let q = Dec::parse("3").unwrap();
        let p = Dec::parse("19.99").unwrap();
        assert_eq!(q.times(p).unwrap().text(), "59.97");
        assert_eq!(
            Dec::parse("-1.5")
                .unwrap()
                .minus(Dec::parse("2").unwrap())
                .unwrap()
                .text(),
            "-3.5"
        );
    }

    #[test]
    fn rounding_and_units() {
        assert_eq!(
            Dec::parse("2.675").unwrap().round(2).unwrap().text(),
            "2.68"
        );
        assert_eq!(
            Dec::parse("-2.675").unwrap().round(2).unwrap().text(),
            "-2.68"
        );
        assert_eq!(
            Dec::parse("2.674").unwrap().round(2).unwrap().text(),
            "2.67"
        );
        assert_eq!(Dec::parse("5").unwrap().round(2).unwrap().text(), "5.00");
        assert_eq!(Dec::from_units("1500000", 6).unwrap().text(), "1.500000");
        assert_eq!(Dec::from_units("5", 3).unwrap().text(), "0.005");
        assert_eq!(Dec::parse("1234567.5").unwrap().grouped(), "1,234,567.5");
    }

    #[test]
    fn rejects_bad_text() {
        for bad in [
            "",
            "-",
            "1e3",
            "1.",
            ".5",
            "0x1",
            "1,5",
            "1234567890123456789",
        ] {
            assert!(Dec::parse(bad).is_none(), "{bad}");
        }
    }
}
