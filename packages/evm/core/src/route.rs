//! `evm.route.split`: split one trade across several constant-product pools so
//! the total output is as large as possible. Every output is computed with the
//! same exact integer rounding as the pool contracts (`getAmountOut`), so the
//! result can be sent as is.
//!
//! Method: start with the whole amount in the best single pool, then move
//! amounts between pools, from large steps down to one unit, whenever a move
//! raises the total. The output of a pool is concave in its input, so this
//! ends at the best split up to rounding. The search is bounded, never
//! random, and gives the same answer for the same input.

use crate::amm::Model;
use crate::{errors, util};
use alloy_primitives::U256;
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::Api;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const BPS: u64 = 10_000;
/// Most pools in one call.
pub const MAX_POOLS: usize = 32;
/// Most pool evaluations in the search. Real inputs use a small fraction.
const MAX_EVALS: u64 = 600_000;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PoolInput {
    /// Your label for the pool, returned with its share. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Pool model. Default `constant_product` (Uniswap v2 style).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<Model>,
    /// Reserve of the token you pay with, in its smallest unit.
    pub reserve_in: String,
    /// Reserve of the token you receive, in its smallest unit.
    pub reserve_out: String,
    /// Pool fee in basis points of the input. Default 30 (0.3%).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_bps: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SplitInput {
    /// Exact amount to sell, in the smallest unit of the input token.
    pub amount_in: String,
    /// Between 1 and 32 pools for the same token pair and direction.
    pub pools: Vec<PoolInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Allocation {
    /// Position of the pool in the request.
    pub pool: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub amount_in: String,
    pub amount_out: String,
    /// Part of `amount_in` kept as fee, rounded down.
    pub fee_amount: String,
    /// Share of the total input, in basis points, rounded down.
    pub share_bps: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SplitOutput {
    pub amount_in: String,
    /// Total output of the split.
    pub amount_out: String,
    /// Pools that receive part of the trade, in request order.
    pub splits: Vec<Allocation>,
    /// Position of the best single pool for the whole amount.
    pub best_single_pool: u32,
    /// Output of that pool alone.
    pub best_single_out: String,
    /// `amount_out` minus `best_single_out`. Never negative.
    pub gain: String,
    pub summary: String,
}

struct Pool {
    rin: U256,
    rout: U256,
    keep: U256,
    fee: U256,
}

fn overflow() -> ApiError {
    ApiError::new(
        &errors::MATH_OVERFLOW,
        "A value does not fit in 256 bits. Check the units of the inputs.",
    )
}

fn mul(a: U256, b: U256) -> ApiResult<U256> {
    a.checked_mul(b).ok_or_else(overflow)
}

impl Pool {
    fn out(&self, a: U256) -> ApiResult<U256> {
        if a.is_zero() {
            return Ok(U256::ZERO);
        }
        let with_fee = mul(a, self.keep)?;
        let den = mul(self.rin, U256::from(BPS))?
            .checked_add(with_fee)
            .ok_or_else(overflow)?;
        Ok(mul(with_fee, self.rout)? / den)
    }
}

fn read_pool(i: usize, p: &PoolInput) -> ApiResult<Pool> {
    let f = |k: &str| format!("pools[{i}].{k}");
    let (Some(Model::ConstantProduct) | None) = p.model;
    let rin = util::u256(&f("reserve_in"), &p.reserve_in)?;
    let rout = util::u256(&f("reserve_out"), &p.reserve_out)?;
    for (v, k) in [(rin, "reserve_in"), (rout, "reserve_out")] {
        if v.is_zero() {
            return Err(ApiError::new(
                &errors::INVALID_POOL_STATE,
                "Both reserves must be above zero.",
            )
            .with_field(f(k)));
        }
    }
    let fee = u64::from(p.fee_bps.unwrap_or(30));
    if fee >= BPS {
        return Err(ApiError::new(
            &errors::INVALID_POOL_STATE,
            "Fee must be below 10000 basis points.",
        )
        .with_field(f("fee_bps")));
    }
    Ok(Pool {
        rin,
        rout,
        keep: U256::from(BPS - fee),
        fee: U256::from(fee),
    })
}

/// Best split of `amount` over `pools`: allocations and their outputs.
fn optimize(pools: &[Pool], amount: U256) -> ApiResult<(Vec<U256>, Vec<U256>)> {
    let n = pools.len();
    let mut best = 0;
    let mut best_out = U256::ZERO;
    for (i, p) in pools.iter().enumerate() {
        let o = p.out(amount)?;
        if o > best_out {
            best = i;
            best_out = o;
        }
    }
    let mut alloc = vec![U256::ZERO; n];
    let mut outs = vec![U256::ZERO; n];
    alloc[best] = amount;
    outs[best] = best_out;
    let mut evals = 0u64;
    let mut step = (amount / U256::from(2)).max(U256::from(1));
    loop {
        for _pass in 0..64 {
            let mut moved = false;
            for i in 0..n {
                for j in 0..n {
                    if i == j || alloc[i].is_zero() {
                        continue;
                    }
                    evals += 2;
                    if evals > MAX_EVALS {
                        return Ok((alloc, outs));
                    }
                    let s = step.min(alloc[i]);
                    let new_i = pools[i].out(alloc[i] - s)?;
                    let new_j = pools[j].out(alloc[j].checked_add(s).ok_or_else(overflow)?)?;
                    if new_i + new_j > outs[i] + outs[j] {
                        alloc[i] -= s;
                        alloc[j] += s;
                        outs[i] = new_i;
                        outs[j] = new_j;
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }
        if step == U256::from(1) {
            break;
        }
        step = (step / U256::from(2)).max(U256::from(1));
    }
    Ok((alloc, outs))
}

pub fn split(input: SplitInput) -> ApiResult<SplitOutput> {
    if input.pools.is_empty() || input.pools.len() > MAX_POOLS {
        return Err(ApiError::invalid(
            "pools",
            format!("Send between 1 and {MAX_POOLS} pools."),
        ));
    }
    let amount = util::u256("amount_in", &input.amount_in)?;
    if amount.is_zero() {
        return Err(ApiError::invalid("amount_in", "Amount must be above zero."));
    }
    let pools = input
        .pools
        .iter()
        .enumerate()
        .map(|(i, p)| read_pool(i, p))
        .collect::<ApiResult<Vec<_>>>()?;
    let (alloc, outs) = optimize(&pools, amount)?;
    let total: U256 = outs.iter().fold(U256::ZERO, |a, b| a + b);
    let mut best = 0usize;
    let mut best_out = U256::ZERO;
    for (i, p) in pools.iter().enumerate() {
        let o = p.out(amount)?;
        if o > best_out {
            best = i;
            best_out = o;
        }
    }
    let bps = U256::from(BPS);
    let splits: Vec<Allocation> = alloc
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.is_zero())
        .map(|(i, a)| Allocation {
            pool: i as u32,
            id: input.pools[i].id.clone(),
            amount_in: a.to_string(),
            amount_out: outs[i].to_string(),
            fee_amount: (*a * pools[i].fee / bps).to_string(),
            share_bps: (*a * bps / amount).to_string(),
        })
        .collect();
    let gain = total.saturating_sub(best_out);
    Ok(SplitOutput {
        summary: format!(
            "Sell {amount} over {} pool{} to receive {total}; {gain} more than the best single pool.",
            splits.len(),
            if splits.len() == 1 { "" } else { "s" },
        ),
        amount_in: amount.to_string(),
        amount_out: total.to_string(),
        splits,
        best_single_pool: best as u32,
        best_single_out: best_out.to_string(),
        gain: gain.to_string(),
    })
}

/// `evm.route.split` 1.0.0.
pub fn split_v1() -> Api {
    Api::builder::<SplitInput, SplitOutput>("evm.route.split", "1.0.0")
        .summary("Split an order across constant-product pools")
        .description("Finds how to split an exact input amount over up to 32 constant-product pools of the same pair so the total output is highest. Outputs use the integer rounding of the pool contracts, so each part can be sent as is. The result is never below the best single pool, which is returned for comparison. The search is deterministic and bounded.")
        .errors(&[
            &errors::INVALID_POOL_STATE,
            &errors::INVALID_NUMBER,
            &errors::MATH_OVERFLOW,
        ])
        .vectors(include_str!("../../vectors/evm.route.split.v1.json"))
        .handler(split)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(rin: &str, rout: &str, fee: u32) -> PoolInput {
        PoolInput {
            id: None,
            model: None,
            reserve_in: rin.into(),
            reserve_out: rout.into(),
            fee_bps: Some(fee),
        }
    }

    #[test]
    fn identical_pools_share_the_trade_and_beat_one_pool() {
        let out = split(SplitInput {
            amount_in: "100000".into(),
            pools: vec![
                pool("1000000", "1000000", 30),
                pool("1000000", "1000000", 30),
            ],
        })
        .unwrap();
        assert_eq!(out.splits.len(), 2);
        let first: i64 = out.splits[0].amount_in.parse().unwrap();
        assert!((first - 50_000).abs() < 1_500, "{first}");
        assert!(out.gain != "0");
    }

    #[test]
    fn never_worse_than_best_single() {
        for amount in [1u64, 7, 1000, 123_457, 10_000_000] {
            let out = split(SplitInput {
                amount_in: amount.to_string(),
                pools: vec![
                    pool("500000", "900000", 30),
                    pool("2000000", "3000000", 5),
                    pool("10000", "20000", 100),
                ],
            })
            .unwrap();
            let total: u128 = out.amount_out.parse().unwrap();
            let single: u128 = out.best_single_out.parse().unwrap();
            assert!(total >= single);
            let spent: u128 = out
                .splits
                .iter()
                .map(|s| s.amount_in.parse::<u128>().unwrap())
                .sum();
            assert_eq!(spent, u128::from(amount));
        }
    }

    #[test]
    fn rejects_bad_inputs() {
        let code = |s: SplitInput| split(s).unwrap_err().code();
        let p = || pool("10", "10", 30);
        assert_eq!(
            code(SplitInput {
                amount_in: "1".into(),
                pools: vec![]
            }),
            "invalid_input"
        );
        assert_eq!(
            code(SplitInput {
                amount_in: "0".into(),
                pools: vec![p()]
            }),
            "invalid_input"
        );
        assert_eq!(
            code(SplitInput {
                amount_in: "1".into(),
                pools: vec![pool("0", "10", 30)]
            }),
            "evm.invalid_pool_state"
        );
        assert_eq!(
            code(SplitInput {
                amount_in: "1".into(),
                pools: vec![pool("10", "10", 10000)]
            }),
            "evm.invalid_pool_state"
        );
        assert_eq!(
            code(SplitInput {
                amount_in: "1".into(),
                pools: vec![p(); 33]
            }),
            "invalid_input"
        );
    }
}
