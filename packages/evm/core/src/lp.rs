//! Concentrated-liquidity (Uniswap v3 style) position math shared by
//! `evm.lp.backtest` and `evm.lp.optimize`, and the backtest itself.
//!
//! Model, in the quote token (token1) as the unit of account, `p` = price of
//! token0 in token1:
//! - a position over `[pa, pb]` with liquidity `L` holds, at price `p`,
//!   `x = L (1/sqrt(p) - 1/sqrt(pb))` token0 and `y = L (sqrt(p) - sqrt(pa))` token1
//!   inside the range, all token0 below it and all token1 above it;
//! - its value is `x p + y`; `L` is set from the capital at the entry price;
//! - the rest of the pool is `pool_depth` of full-range liquidity
//!   (`L_pool = pool_depth / (2 sqrt(p0))`); while the price is in range the position
//!   earns `volume * fee * L / (L + L_pool)` per period;
//! - a period counts as in range when its closing price is within `[lower, upper]`.
//!
//! Prices and volumes are models, not balances, so they are `f64` inside; every
//! number in the answer is a decimal string with 8 decimals. The math uses only
//! `+ - * /` and `sqrt` (exactly rounded), so results do not depend on the platform.

use crate::errors;
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::{Api, Ctx, JobIo, JobPlan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// Most price points in one series.
pub const MAX_POINTS: usize = 100_000;

/// A decimal string (`123`, `0.0005`) as a number. No sign, no exponent.
pub(crate) fn decimal(field: &str, s: &str, allow_zero: bool) -> ApiResult<f64> {
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    let ok = !int.is_empty()
        && digits(int)
        && digits(frac)
        && s.len() <= 40
        && (!s.contains('.') || !frac.is_empty());
    let v = if ok { s.parse::<f64>().ok() } else { None };
    match v {
        Some(v) if v.is_finite() && (v > 0.0 || (allow_zero && v == 0.0)) => Ok(v),
        _ => Err(ApiError::new(
            &errors::INVALID_SERIES,
            if allow_zero {
                "Expected a non-negative decimal number such as \"2500.5\"."
            } else {
                "Expected a positive decimal number such as \"2500.5\"."
            },
        )
        .with_field(field)),
    }
}

/// A number as a decimal string with 8 decimals (`-0` is written `0`).
pub(crate) fn fx(v: f64) -> String {
    let s = format!("{v:.8}");
    if s.starts_with('-') && s[1..].bytes().all(|b| b == b'0' || b == b'.') {
        s[1..].to_string()
    } else {
        s
    }
}

pub(crate) fn fee_rate(fee_bps: u32) -> ApiResult<f64> {
    if fee_bps > 10_000 {
        return Err(ApiError::invalid("fee_bps", "At most 10000 (100%)."));
    }
    Ok(f64::from(fee_bps) / 10_000.0)
}

/// Token amounts per unit of liquidity at square-root price `sp`.
fn unit_amounts(sp: f64, sa: f64, sb: f64) -> (f64, f64) {
    if sp <= sa {
        (1.0 / sa - 1.0 / sb, 0.0)
    } else if sp >= sb {
        (0.0, sb - sa)
    } else {
        (1.0 / sp - 1.0 / sb, sp - sa)
    }
}

/// A position: its liquidity and the square roots of its range.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Position {
    pub l: f64,
    pub sa: f64,
    pub sb: f64,
}

impl Position {
    pub fn open(capital: f64, entry: f64, lower: f64, upper: f64) -> Position {
        let (sa, sb) = (lower.sqrt(), upper.sqrt());
        let (x, y) = unit_amounts(entry.sqrt(), sa, sb);
        Position {
            l: capital / (x * entry + y),
            sa,
            sb,
        }
    }
    /// Token0 and token1 held at `price`.
    pub fn amounts(&self, price: f64) -> (f64, f64) {
        let (x, y) = unit_amounts(price.sqrt(), self.sa, self.sb);
        (self.l * x, self.l * y)
    }
    /// Value in quote units at `price`.
    pub fn value(&self, price: f64) -> f64 {
        let (x, y) = self.amounts(price);
        x * price + y
    }
}

/// Share of the fees of a period in range: `L / (L + L_pool)`.
pub(crate) fn fee_share(l: f64, pool_depth: f64, entry: f64) -> f64 {
    let pool = pool_depth / (2.0 * entry.sqrt());
    l / (l + pool)
}

pub(crate) fn check_range(lower: &str, upper: &str) -> ApiResult<(f64, f64)> {
    let lo = decimal("lower", lower, false)?;
    let hi = decimal("upper", upper, false)?;
    if lo >= hi {
        return Err(
            ApiError::new(&errors::INVALID_RANGE, "`lower` must be below `upper`.")
                .with_field("lower"),
        );
    }
    Ok((lo, hi))
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// Closing price of token0 in token1 (decimal string). The first point is the entry price.
    pub price: String,
    /// Volume traded in the period, in token1 (decimal string). Ignored on the first point.
    pub volume: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BacktestInput {
    /// Oldest first, 2 to 100,000 points.
    pub series: Vec<Point>,
    /// Lower end of the range, in the price unit of the series.
    pub lower: String,
    pub upper: String,
    /// Value put into the position at the first price, in token1.
    pub capital: String,
    /// Pool fee in basis points of the volume. Default 30 (0.3%).
    #[serde(default)]
    pub fee_bps: Option<u32>,
    /// Value of the other liquidity in the pool, in token1, treated as full range. Default 0: no one else provides liquidity.
    #[serde(default)]
    pub pool_depth: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BacktestOutput {
    pub periods: u64,
    pub periods_in_range: u64,
    /// Share of periods spent in range, 0 to 1.
    pub time_in_range: String,
    pub capital: String,
    /// Fees earned over the series, in token1.
    pub fees_earned: String,
    /// Value of the position at the last price, fees not included.
    pub final_value: String,
    /// Value at the last price of the tokens first deposited, held outside the pool.
    pub hold_value: String,
    /// `final_value - hold_value`: the loss against holding (negative or zero).
    pub impermanent_loss: String,
    /// `final_value / hold_value - 1`.
    pub impermanent_loss_ratio: String,
    /// `final_value + fees_earned - capital`.
    pub net_pnl: String,
    pub net_pnl_ratio: String,
    /// `final_value + fees_earned - hold_value`: what providing liquidity added over holding.
    pub net_vs_hold: String,
    pub final_token0: String,
    pub final_token1: String,
    /// Result file: CSV, one line per period.
    pub result_format: String,
    pub summary: String,
}

struct Parsed {
    prices: Vec<f64>,
    volumes: Vec<f64>,
    lower: f64,
    upper: f64,
    capital: f64,
    fee: f64,
    depth: f64,
}

fn parse(i: &BacktestInput) -> ApiResult<Parsed> {
    if i.series.len() < 2 {
        return Err(
            ApiError::new(&errors::INVALID_SERIES, "A series needs at least 2 points.")
                .with_field("series"),
        );
    }
    if i.series.len() > MAX_POINTS {
        return Err(ApiError::new(
            &errors::TOO_MANY_ROWS,
            format!("A series takes at most {MAX_POINTS} points."),
        )
        .with_field("series"));
    }
    let mut prices = Vec::with_capacity(i.series.len());
    let mut volumes = Vec::with_capacity(i.series.len());
    for (n, p) in i.series.iter().enumerate() {
        prices.push(decimal(&format!("series[{n}].price"), &p.price, false)?);
        volumes.push(decimal(&format!("series[{n}].volume"), &p.volume, true)?);
    }
    let (lower, upper) = check_range(&i.lower, &i.upper)?;
    let depth = match &i.pool_depth {
        Some(d) => decimal("pool_depth", d, true)?,
        None => 0.0,
    };
    Ok(Parsed {
        prices,
        volumes,
        lower,
        upper,
        capital: decimal("capital", &i.capital, false)?,
        fee: fee_rate(i.fee_bps.unwrap_or(30))?,
        depth,
    })
}

fn validate(i: &BacktestInput) -> ApiResult<JobPlan> {
    parse(i)?;
    Ok(JobPlan {
        units: i.series.len() as i64,
        uploads: Vec::new(),
    })
}

const TIMELINE_HEADER: &str = "period,price,in_range,position_value,hold_value,fees_cumulative\n";

async fn run(input: BacktestInput, _ctx: Ctx, io: Rc<dyn JobIo>) -> ApiResult<BacktestOutput> {
    let p = parse(&input)?;
    let n = p.prices.len();
    let entry = p.prices[0];
    let pos = Position::open(p.capital, entry, p.lower, p.upper);
    let share = fee_share(pos.l, p.depth, entry);
    let (x0, y0) = pos.amounts(entry);
    let mut out = io.create_output("text/csv", "csv").await?;
    let mut buf = String::from(TIMELINE_HEADER);
    let mut fees = 0.0f64;
    let mut in_range = 0u64;
    for t in 0..n {
        let price = p.prices[t];
        let inside = price >= p.lower && price <= p.upper;
        if t > 0 && inside {
            in_range += 1;
            fees += p.volumes[t] * p.fee * share;
        }
        buf += &format!(
            "{t},{},{},{},{},{}\n",
            fx(price),
            u8::from(inside),
            fx(pos.value(price)),
            fx(x0 * price + y0),
            fx(fees)
        );
        if buf.len() >= 64 * 1024 {
            out.write(buf.as_bytes()).await?;
            buf.clear();
            io.progress((100 * t / n).min(99) as u8).await;
        }
    }
    out.write(buf.as_bytes()).await?;
    out.finish(n as u64).await?;

    let last = p.prices[n - 1];
    let (fx1, fy1) = pos.amounts(last);
    let final_value = pos.value(last);
    let hold = x0 * last + y0;
    let periods = (n - 1) as u64;
    let net = final_value + fees - p.capital;
    Ok(BacktestOutput {
        periods,
        periods_in_range: in_range,
        time_in_range: fx(in_range as f64 / periods as f64),
        capital: fx(p.capital),
        fees_earned: fx(fees),
        final_value: fx(final_value),
        hold_value: fx(hold),
        impermanent_loss: fx(final_value - hold),
        impermanent_loss_ratio: fx(final_value / hold - 1.0),
        net_pnl: fx(net),
        net_pnl_ratio: fx(net / p.capital),
        net_vs_hold: fx(final_value + fees - hold),
        final_token0: fx(fx1),
        final_token1: fx(fy1),
        result_format: "csv".into(),
        summary: format!(
            "In range {in_range} of {periods} periods; fees {}, impermanent loss {}, net {}.",
            fx(fees),
            fx(final_value - hold),
            fx(net)
        ),
    })
}

pub fn backtest_v1() -> Api {
    Api::builder::<BacktestInput, BacktestOutput>("evm.lp.backtest", "1.0.0")
        .summary("Backtest a concentrated-liquidity position over a price and volume series")
        .description("Replays a Uniswap v3 style position over your price and volume series: fees earned while the price is in range, impermanent loss against holding, time in range and net return, plus a per-period CSV timeline. Fees use `volume * fee * share`, where the share is the position's liquidity over its liquidity plus the rest of the pool (`pool_depth`, taken as full range). A period is in range when its closing price is. Runs as a job: the call answers 202 with a job id.")
        .errors(&[
            &errors::INVALID_SERIES,
            &errors::INVALID_RANGE,
            &errors::TOO_MANY_ROWS,
        ])
        .vectors(include_str!("../../vectors/evm.lp.backtest.v1.json"))
        .job(validate, run)
}

#[cfg(test)]
mod tests;
