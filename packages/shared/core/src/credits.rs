//! The credit and its integer sub-unit, the millicredit (ADR-029).
//!
//! One credit is USD 0.01 at list price; one millicredit (mc) is a thousandth
//! of a credit. Every stored or computed amount (the AccountDO wallet, D1
//! ledgers and orders, raw events, usage aggregates, worker-to-worker JSON) is
//! an integer count of millicredits. Customers see credits: a decimal string
//! with up to three decimals (`"0.001"`, `"2999.995"`, `"3000"`) in JSON
//! bodies, the `X-Credits-*` headers, MCP output and docs. [`Credits`] is the
//! only conversion between the two; there are no floats on either side.

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Millicredits in one credit.
pub const MC_PER_CREDIT: i64 = 1000;

/// An amount of credits, held as whole millicredits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Credits(i64);

impl Credits {
    pub const ZERO: Credits = Credits(0);

    /// From millicredits.
    pub const fn from_mc(mc: i64) -> Self {
        Credits(mc)
    }

    /// From whole credits; `None` on overflow.
    pub fn from_whole(credits: i64) -> Option<Self> {
        credits.checked_mul(MC_PER_CREDIT).map(Credits)
    }

    /// The amount in millicredits.
    pub const fn mc(self) -> i64 {
        self.0
    }

    /// Whether the amount is a whole number of credits.
    pub const fn is_whole(self) -> bool {
        self.0 % MC_PER_CREDIT == 0
    }

    /// Parse a decimal credit amount with at most three decimals: `"12"`,
    /// `"0.001"`, `"-1.5"`. Exponents, signs other than a leading `-`, empty
    /// parts and more than three decimals are rejected.
    pub fn parse(s: &str) -> Option<Self> {
        let (neg, body) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s),
        };
        let (whole, frac) = match body.split_once('.') {
            Some((w, f)) => (w, f),
            None => (body, ""),
        };
        let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty()
            || !digits(whole)
            || !digits(frac)
            || frac.len() > 3
            || (body.contains('.') && frac.is_empty())
        {
            return None;
        }
        let w: i64 = whole.parse().ok()?;
        let f: i64 = if frac.is_empty() {
            0
        } else {
            format!("{frac:0<3}").parse().ok()?
        };
        let mc = w.checked_mul(MC_PER_CREDIT)?.checked_add(f)?;
        Some(Credits(if neg { -mc } else { mc }))
    }
}

/// Millicredits as a credit string: `1` → `"0.001"`, `3_000_000` → `"3000"`.
pub fn credits_str(mc: i64) -> String {
    Credits::from_mc(mc).to_string()
}

impl fmt::Display for Credits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let unit = MC_PER_CREDIT.unsigned_abs();
        let (whole, frac) = (abs / unit, abs % unit);
        if frac == 0 {
            return write!(f, "{sign}{whole}");
        }
        let frac = format!("{frac:03}");
        write!(f, "{sign}{whole}.{}", frac.trim_end_matches('0'))
    }
}

impl Serialize for Credits {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// A decimal string (`"0.005"`) or a JSON integer of whole credits (`3000`).
impl<'de> Deserialize<'de> for Credits {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Credits;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "a whole number of credits or a decimal string with at most three decimals",
                )
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Credits, E> {
                Credits::from_whole(v).ok_or_else(|| E::custom("credits out of range"))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Credits, E> {
                i64::try_from(v)
                    .ok()
                    .and_then(Credits::from_whole)
                    .ok_or_else(|| E::custom("credits out of range"))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Credits, E> {
                Credits::parse(v).ok_or_else(|| E::custom(format!("not a credit amount: {v}")))
            }
        }
        d.deserialize_any(V)
    }
}

impl schemars::JsonSchema for Credits {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Credits".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^-?[0-9]+(\\.[0-9]{1,3})?$",
            "description": "Credits as a decimal string with at most three decimals. One credit is USD 0.01 at list price."
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_with_up_to_three_decimals() {
        for (mc, s) in [
            (0, "0"),
            (1, "0.001"),
            (5, "0.005"),
            (20, "0.02"),
            (500, "0.5"),
            (1000, "1"),
            (2_999_995, "2999.995"),
            (3_000_000, "3000"),
            (-1_500, "-1.5"),
            (-1, "-0.001"),
        ] {
            assert_eq!(credits_str(mc), s, "{mc}");
            assert_eq!(Credits::parse(s), Some(Credits::from_mc(mc)), "{s}");
        }
    }

    #[test]
    fn rejects_what_is_not_a_credit_amount() {
        for s in [
            "", "-", ".5", "1.", "1.0001", "1e3", "+1", "1,000", " 1", "0x10", "--1",
        ] {
            assert_eq!(Credits::parse(s), None, "{s:?}");
        }
        assert_eq!(Credits::parse("1.50"), Some(Credits::from_mc(1_500)));
    }

    #[test]
    fn serde_round_trip() {
        let c: Credits = serde_json::from_str("3000").unwrap();
        assert_eq!(c.mc(), 3_000_000);
        let c: Credits = serde_json::from_str("\"0.005\"").unwrap();
        assert_eq!(c.mc(), 5);
        assert_eq!(serde_json::to_string(&c).unwrap(), "\"0.005\"");
        assert!(serde_json::from_str::<Credits>("0.5").is_err(), "no floats");
        assert!(serde_json::from_str::<Credits>(&i64::MAX.to_string()).is_err());
        assert!(Credits::from_mc(1_000).is_whole() && !Credits::from_mc(1).is_whole());
    }
}
