//! `evm.liquidation.price`: the collateral price at which a position becomes
//! liquidatable under the threshold model used by Aave, Compound and forks:
//! health factor = collateral value * liquidation threshold / debt value, and
//! the position can be liquidated below 1.

use crate::{errors, units, util};
use alloy_primitives::U256;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;

/// Decimals of every price this API returns.
pub const PRICE_DECIMALS: usize = 18;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PriceInput {
    /// Collateral amount in the token's smallest unit.
    pub collateral_amount: String,
    pub collateral_decimals: u8,
    /// Debt amount in the debt token's smallest unit.
    pub debt_amount: String,
    pub debt_decimals: u8,
    /// Liquidation threshold in basis points of collateral value, 1 to 10000 (8250 = 82.5%).
    pub liquidation_threshold_bps: u32,
    /// Current price of one whole collateral token in whole debt tokens, as a decimal string such as "2500.5". Optional: adds the health factor and the distance to liquidation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_price: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PriceOutput {
    /// Price of one whole collateral token, in whole debt tokens, with 18 decimals, at which health factor equals 1.
    pub liquidation_price: String,
    /// With `current_price`: collateral value * threshold / debt, 4 decimals. Below 1 the position is liquidatable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_factor: Option<String>,
    /// With `current_price`: how far the price can fall before liquidation, in basis points of the current price, rounded down. 0 when already liquidatable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop_to_liquidation_bps: Option<String>,
    pub summary: String,
}

fn bad(field: &str, msg: &str) -> ApiError {
    ApiError::new(&errors::INVALID_POSITION, msg).with_field(field)
}

fn pow10(n: u8) -> U256 {
    U256::from(10).pow(U256::from(n))
}

fn overflow() -> ApiError {
    ApiError::new(
        &errors::MATH_OVERFLOW,
        "A product does not fit in 256 bits.",
    )
}

/// A decimal string such as "2500.5" as an integer scaled by 10^18.
fn price_fixed(field: &str, s: &str) -> ApiResult<U256> {
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    let digits_ok = |p: &str| p.bytes().all(|c| c.is_ascii_digit());
    if int.is_empty() || !digits_ok(int) || !digits_ok(frac) || frac.len() > PRICE_DECIMALS {
        return Err(ApiError::new(
            &errors::INVALID_NUMBER,
            "Price must be a decimal string with at most 18 decimals.",
        )
        .with_field(field));
    }
    let joined = format!("{int}{frac}{}", "0".repeat(PRICE_DECIMALS - frac.len()));
    util::u256(field, &joined)
}

pub fn price(input: PriceInput) -> ApiResult<PriceOutput> {
    let coll = util::u256("collateral_amount", &input.collateral_amount)?;
    let debt = util::u256("debt_amount", &input.debt_amount)?;
    let thr = input.liquidation_threshold_bps;
    if coll.is_zero() {
        return Err(bad("collateral_amount", "Collateral must be above zero."));
    }
    if debt.is_zero() {
        return Err(bad("debt_amount", "Debt must be above zero."));
    }
    if !(1..=10_000).contains(&thr) {
        return Err(bad(
            "liquidation_threshold_bps",
            "Threshold must be between 1 and 10000 basis points.",
        ));
    }
    if input.collateral_decimals > 36 || input.debt_decimals > 36 {
        return Err(bad("collateral_decimals", "Decimals must be 36 or less."));
    }
    // price = (debt / 10^dd) / ((coll / 10^cd) * thr / 10^4)
    let num = debt
        .checked_mul(pow10(input.collateral_decimals))
        .and_then(|n| n.checked_mul(U256::from(10_000)))
        .ok_or_else(overflow)?;
    let den = coll
        .checked_mul(pow10(input.debt_decimals))
        .and_then(|d| d.checked_mul(U256::from(thr)))
        .ok_or_else(overflow)?;
    let liq = units::ratio_fixed(num, den, PRICE_DECIMALS);
    let liq_fixed = {
        // Same value as an integer scaled by 10^18, rounded half up like the string.
        let scale = pow10(PRICE_DECIMALS as u8);
        let q = num.checked_mul(scale).ok_or_else(overflow)? / den;
        let r = num.checked_mul(scale).ok_or_else(overflow)? % den;
        if r.saturating_mul(U256::from(2)) >= den {
            q + U256::from(1)
        } else {
            q
        }
    };
    let (health_factor, drop) = match &input.current_price {
        None => (None, None),
        Some(p) => {
            let cur = price_fixed("current_price", p)?;
            if cur.is_zero() {
                return Err(bad("current_price", "Price must be above zero."));
            }
            // health = liq_price_unrounded relation: HF = cur / liq.
            let hf = units::ratio_fixed(
                cur.checked_mul(den).ok_or_else(overflow)?,
                num.checked_mul(pow10(PRICE_DECIMALS as u8))
                    .ok_or_else(overflow)?,
                4,
            );
            let drop = if liq_fixed >= cur {
                U256::ZERO
            } else {
                (cur - liq_fixed)
                    .checked_mul(U256::from(10_000))
                    .ok_or_else(overflow)?
                    / cur
            };
            (Some(hf), Some(drop.to_string()))
        }
    };
    Ok(PriceOutput {
        summary: format!("Liquidation at {liq} debt tokens per collateral token."),
        liquidation_price: liq,
        health_factor,
        drop_to_liquidation_bps: drop,
    })
}

/// `evm.liquidation.price` 1.0.0.
pub fn price_v1() -> Api {
    Api::builder::<PriceInput, PriceOutput>("evm.liquidation.price", "1.0.0")
        .summary("Liquidation price of a lending position")
        .description("Threshold model of Aave, Compound and forks: a position is liquidatable when collateral value times the liquidation threshold falls below the debt. Returns the collateral price (in debt tokens) at which that happens, and with a current price the health factor and the drop that remains.")
        .errors(&[
            &errors::INVALID_NUMBER,
            &errors::INVALID_POSITION,
            &errors::MATH_OVERFLOW,
        ])
        .vectors(include_str!("../../vectors/evm.liquidation.price.v1.json"))
        .handler(price)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(
        coll: &str,
        cd: u8,
        debt: &str,
        dd: u8,
        thr: u32,
        cur: Option<&str>,
    ) -> ApiResult<PriceOutput> {
        price(PriceInput {
            collateral_amount: coll.into(),
            collateral_decimals: cd,
            debt_amount: debt.into(),
            debt_decimals: dd,
            liquidation_threshold_bps: thr,
            current_price: cur.map(Into::into),
        })
    }

    #[test]
    fn two_eth_against_three_thousand_dollars() {
        // 2 ETH at 82.5% threshold, 3000 USDC debt: liquidation at 3000 / (2 * 0.825) = 1818.18...
        let o = p(
            "2000000000000000000",
            18,
            "3000000000",
            6,
            8250,
            Some("2500"),
        )
        .unwrap();
        assert_eq!(o.liquidation_price, "1818.181818181818181818");
        assert_eq!(o.health_factor.as_deref(), Some("1.3750"));
        assert_eq!(o.drop_to_liquidation_bps.as_deref(), Some("2727"));
    }

    #[test]
    fn already_liquidatable_has_zero_drop() {
        let o = p(
            "1000000000000000000",
            18,
            "3000000000",
            6,
            8000,
            Some("3000"),
        )
        .unwrap();
        assert_eq!(o.drop_to_liquidation_bps.as_deref(), Some("0"));
        assert_eq!(o.health_factor.as_deref(), Some("0.8000"));
    }

    #[test]
    fn rejects_empty_positions() {
        assert_eq!(
            p("0", 18, "1", 6, 8000, None).unwrap_err().code(),
            "evm.invalid_position"
        );
        assert_eq!(
            p("1", 18, "1", 6, 0, None).unwrap_err().code(),
            "evm.invalid_position"
        );
        assert_eq!(
            p("1", 18, "1", 6, 10001, None).unwrap_err().code(),
            "evm.invalid_position"
        );
        assert_eq!(
            p("1", 18, "1", 6, 8000, Some("1.5.2")).unwrap_err().code(),
            "evm.invalid_number"
        );
    }
}
