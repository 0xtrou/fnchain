//! `evm.amm.quote`: constant-product (Uniswap v2 style) swap math in exact
//! integers, with the same rounding as the router (`getAmountOut` and
//! `getAmountIn`). Other pool models are added as new `model` values.

use crate::{errors, util};
use alloy_primitives::U256;
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::Api;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const BPS: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    /// x * y = k with a proportional fee on the input (Uniswap v2, Sushiswap and forks).
    ConstantProduct,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuoteInput {
    pub model: Model,
    /// Reserve of the token you pay with, in its smallest unit.
    pub reserve_in: String,
    /// Reserve of the token you receive, in its smallest unit.
    pub reserve_out: String,
    /// Exact input amount: the quote returns the output. Send this or `amount_out`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_in: Option<String>,
    /// Exact output amount: the quote returns the input needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_out: Option<String>,
    /// Pool fee in basis points of the input. Default 30 (0.3%).
    #[serde(default)]
    pub fee_bps: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct QuoteOutput {
    pub amount_in: String,
    pub amount_out: String,
    /// Part of `amount_in` kept as fee, rounded down.
    pub fee_amount: String,
    /// Shortfall of the execution price against the pool's spot price before the trade, in basis points, rounded down. Includes the fee.
    pub price_impact_bps: String,
    pub reserve_in_after: String,
    pub reserve_out_after: String,
    pub summary: String,
}

fn mul(a: U256, b: U256) -> ApiResult<U256> {
    a.checked_mul(b).ok_or_else(|| {
        ApiError::new(
            &errors::MATH_OVERFLOW,
            "A product does not fit in 256 bits.",
        )
    })
}

fn add(a: U256, b: U256) -> ApiResult<U256> {
    a.checked_add(b)
        .ok_or_else(|| ApiError::new(&errors::MATH_OVERFLOW, "A sum does not fit in 256 bits."))
}

pub fn quote(input: QuoteInput) -> ApiResult<QuoteOutput> {
    let Model::ConstantProduct = input.model;
    let rin = util::u256("reserve_in", &input.reserve_in)?;
    let rout = util::u256("reserve_out", &input.reserve_out)?;
    if rin.is_zero() || rout.is_zero() {
        return Err(ApiError::new(
            &errors::INVALID_POOL_STATE,
            "Both reserves must be above zero.",
        )
        .with_field(if rin.is_zero() {
            "reserve_in"
        } else {
            "reserve_out"
        }));
    }
    let fee = u64::from(input.fee_bps.unwrap_or(30));
    if fee >= BPS {
        return Err(ApiError::new(
            &errors::INVALID_POOL_STATE,
            "Fee must be below 10000 basis points.",
        )
        .with_field("fee_bps"));
    }
    let keep = U256::from(BPS - fee);
    let bps = U256::from(BPS);
    let (ain, aout) = match (&input.amount_in, &input.amount_out) {
        (Some(a), None) => {
            let ain = util::u256("amount_in", a)?;
            if ain.is_zero() {
                return Err(ApiError::invalid("amount_in", "Amount must be above zero."));
            }
            let with_fee = mul(ain, keep)?;
            let aout = mul(with_fee, rout)? / add(mul(rin, bps)?, with_fee)?;
            (ain, aout)
        }
        (None, Some(a)) => {
            let aout = util::u256("amount_out", a)?;
            if aout.is_zero() {
                return Err(ApiError::invalid(
                    "amount_out",
                    "Amount must be above zero.",
                ));
            }
            if aout >= rout {
                return Err(ApiError::new(
                    &errors::INSUFFICIENT_LIQUIDITY,
                    "The pool holds less than the output you asked for.",
                )
                .with_field("amount_out"));
            }
            let num = mul(mul(rin, aout)?, bps)?;
            let den = mul(rout - aout, keep)?;
            (add(num / den, U256::from(1))?, aout)
        }
        _ => {
            return Err(ApiError::invalid(
                "amount_in",
                "Send exactly one of `amount_in` or `amount_out`.",
            ));
        }
    };
    let fee_amount = mul(ain, U256::from(fee))? / bps;
    // impact = 1 - (aout / ain) / (rout / rin), in basis points, floored.
    let ideal = mul(ain, rout)?;
    let got = mul(mul(aout, rin)?, bps)?;
    let impact = bps.saturating_sub(got / ideal);
    let rin_after = add(rin, ain)?;
    let rout_after = rout - aout;
    Ok(QuoteOutput {
        summary: format!("Pay {ain} to receive {aout}; price impact {impact} bps."),
        amount_in: ain.to_string(),
        amount_out: aout.to_string(),
        fee_amount: fee_amount.to_string(),
        price_impact_bps: impact.to_string(),
        reserve_in_after: rin_after.to_string(),
        reserve_out_after: rout_after.to_string(),
    })
}

/// `evm.amm.quote` 1.0.0.
pub fn quote_v1() -> Api {
    Api::builder::<QuoteInput, QuoteOutput>("evm.amm.quote", "1.0.0")
        .summary("Quote a constant-product swap")
        .description("Exact-integer swap math for x * y = k pools (Uniswap v2 and forks) with the router's rounding. Give the reserves and either the input or the output amount; get the other side, the fee, the price impact and the reserves after the trade. Other pool models arrive as new `model` values.")
        .errors(&[
            &errors::INVALID_NUMBER,
            &errors::INVALID_POOL_STATE,
            &errors::INSUFFICIENT_LIQUIDITY,
            &errors::MATH_OVERFLOW,
        ])
        .vectors(include_str!("../../vectors/evm.amm.quote.v1.json"))
        .handler(quote)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(rin: &str, rout: &str, ain: Option<&str>, aout: Option<&str>) -> ApiResult<QuoteOutput> {
        quote(QuoteInput {
            model: Model::ConstantProduct,
            reserve_in: rin.into(),
            reserve_out: rout.into(),
            amount_in: ain.map(Into::into),
            amount_out: aout.map(Into::into),
            fee_bps: None,
        })
    }

    #[test]
    fn exact_in_never_returns_more_than_the_invariant_allows() {
        let (rin, rout) = (
            U256::from(5_000_000_000u64),
            U256::from(2_000_000_000_000u64),
        );
        for i in 1..200u64 {
            let ain = i * 7_919_003;
            let out = q(
                &rin.to_string(),
                &rout.to_string(),
                Some(&ain.to_string()),
                None,
            )
            .unwrap();
            let aout: U256 = out.amount_out.parse().unwrap();
            let k_before = rin * rout;
            let k_after = (rin + U256::from(ain)) * (rout - aout);
            assert!(k_after >= k_before, "k shrank at {ain}");
        }
    }

    #[test]
    fn exact_out_pays_enough_for_the_output() {
        for i in 1..100u64 {
            let want = (i * 1_000_003).to_string();
            let inp = q("1000000000", "900000000", None, Some(&want)).unwrap();
            let back = q("1000000000", "900000000", Some(&inp.amount_in), None).unwrap();
            let got: u64 = back.amount_out.parse().unwrap();
            assert!(got >= want.parse::<u64>().unwrap());
        }
    }

    #[test]
    fn rejects_bad_pools() {
        assert_eq!(
            q("0", "1", Some("1"), None).unwrap_err().code(),
            "evm.invalid_pool_state"
        );
        assert_eq!(
            q("10", "10", None, Some("10")).unwrap_err().code(),
            "evm.insufficient_liquidity"
        );
        let huge = U256::MAX.to_string();
        assert_eq!(
            q(&huge, &huge, Some(&huge), None).unwrap_err().code(),
            "evm.math_overflow"
        );
    }
}
