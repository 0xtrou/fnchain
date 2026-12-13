//! `evm.lp.optimize`: pick the range of a concentrated-liquidity position by
//! Monte Carlo. It uses the position and fee model of [`crate::lp`].
//!
//! Prices follow `p[t+1] = p[t] * max(1 + sigma * z, 1e-6)` with `z` the sum of
//! twelve uniform draws minus six (mean 0, variance 1). The draws come from a
//! seeded SplitMix64, so the same input and seed give the same answer on every
//! platform. Every candidate range is scored on the same paths. The score is the
//! mean of `fees + (final value - hold value)`: what providing liquidity adds over
//! holding the tokens.

use crate::errors;
use crate::lp::{self, Position, decimal, fee_rate, fee_share, fx};
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::{Api, Ctx, JobIo, JobPlan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// Most `paths * periods * candidates` one job simulates.
pub const MAX_STEPS: u64 = 200_000_000;
const DEFAULT_WIDTHS: [u32; 10] = [100, 200, 300, 500, 750, 1000, 1500, 2000, 3000, 5000];

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OptimizeInput {
    /// Price to enter at (token0 in token1). Default: the last point of `prices`.
    #[serde(default)]
    pub start_price: Option<String>,
    /// Standard deviation of the return of one period, such as "0.02". Send this or `prices`.
    #[serde(default)]
    pub volatility: Option<String>,
    /// Price history, oldest first, 3 to 100,000 points: the volatility is the sample standard deviation of its period returns.
    #[serde(default)]
    pub prices: Option<Vec<String>>,
    /// Number of periods the position is held, 1 to 10,000.
    pub periods: u32,
    /// Expected volume per period, in token1.
    pub volume_per_period: String,
    /// Value to put into the position, in token1.
    pub capital: String,
    /// Value of the other liquidity in the pool, in token1, taken as full range. Default 0.
    #[serde(default)]
    pub pool_depth: Option<String>,
    /// Pool fee in basis points of the volume. Default 30.
    #[serde(default)]
    pub fee_bps: Option<u32>,
    /// Simulated paths, 1 to 10,000. Default 500.
    #[serde(default)]
    pub paths: Option<u32>,
    /// Candidate half-widths in basis points of the entry price (a range is entry * (1 -/+ width)), each from 1 to 9,999. Default: 100, 200, 300, 500, 750, 1000, 1500, 2000, 3000, 5000.
    #[serde(default)]
    pub half_widths_bps: Option<Vec<u32>>,
    /// Seed of the random draws. Default 1.
    #[serde(default)]
    pub seed: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Candidate {
    pub half_width_bps: u32,
    pub lower: String,
    pub upper: String,
    /// Mean fees over the paths, in token1.
    pub expected_fees: String,
    /// Mean of `final value - hold value`, in token1 (negative or zero).
    pub expected_il: String,
    /// `expected_fees + expected_il`.
    pub expected_net: String,
    /// 5th percentile of the net result over the paths.
    pub p5_net: String,
    pub time_in_range: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OptimizeOutput {
    /// The candidate with the highest expected net result.
    pub best: Candidate,
    pub volatility: String,
    pub start_price: String,
    pub paths: u32,
    pub periods: u32,
    pub candidates: u32,
    /// Result file: CSV, one line per candidate range.
    pub result_format: String,
    pub summary: String,
}

struct Setup {
    entry: f64,
    sigma: f64,
    periods: usize,
    volume: f64,
    capital: f64,
    depth: f64,
    fee: f64,
    paths: usize,
    widths: Vec<u32>,
    seed: u64,
}

fn estimate_volatility(prices: &[f64]) -> ApiResult<f64> {
    let returns: Vec<f64> = prices.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let var = returns.iter().map(|r| (r - mean) * (r - mean)).sum::<f64>() / (n - 1.0);
    let sigma = var.sqrt();
    if sigma > 0.0 {
        Ok(sigma)
    } else {
        Err(ApiError::new(
            &errors::INVALID_SERIES,
            "The prices never change, so there is no volatility to simulate.",
        )
        .with_field("prices"))
    }
}

fn setup(i: &OptimizeInput) -> ApiResult<Setup> {
    let history = match &i.prices {
        Some(ps) => {
            if ps.len() < 3 || ps.len() > lp::MAX_POINTS {
                return Err(ApiError::new(
                    &errors::INVALID_SERIES,
                    format!("`prices` needs 3 to {} points.", lp::MAX_POINTS),
                )
                .with_field("prices"));
            }
            let mut v = Vec::with_capacity(ps.len());
            for (n, p) in ps.iter().enumerate() {
                v.push(decimal(&format!("prices[{n}]"), p, false)?);
            }
            Some(v)
        }
        None => None,
    };
    let sigma = match (&i.volatility, &history) {
        (Some(_), Some(_)) | (None, None) => {
            return Err(ApiError::invalid(
                "volatility",
                "Send either `volatility` or `prices`.",
            ));
        }
        (Some(v), None) => decimal("volatility", v, false)?,
        (None, Some(h)) => estimate_volatility(h)?,
    };
    if sigma >= 1.0 {
        return Err(ApiError::invalid(
            "volatility",
            "The volatility of one period must be below 1 (100%).",
        ));
    }
    let entry = match (&i.start_price, &history) {
        (Some(s), _) => decimal("start_price", s, false)?,
        (None, Some(h)) => h[h.len() - 1],
        (None, None) => {
            return Err(ApiError::invalid(
                "start_price",
                "`start_price` is required.",
            ));
        }
    };
    let periods = i.periods as usize;
    let paths = i.paths.unwrap_or(500) as usize;
    if periods == 0 || periods > 10_000 {
        return Err(ApiError::invalid("periods", "Between 1 and 10000."));
    }
    if paths == 0 || paths > 10_000 {
        return Err(ApiError::invalid("paths", "Between 1 and 10000."));
    }
    let widths = i
        .half_widths_bps
        .clone()
        .unwrap_or_else(|| DEFAULT_WIDTHS.to_vec());
    if widths.is_empty() || widths.len() > 100 || widths.iter().any(|w| *w == 0 || *w >= 10_000) {
        return Err(ApiError::invalid(
            "half_widths_bps",
            "1 to 100 widths, each from 1 to 9999 basis points.",
        ));
    }
    let steps = paths as u64 * periods as u64 * widths.len() as u64;
    if steps > MAX_STEPS {
        return Err(ApiError::new(
            &errors::WORK_TOO_LARGE,
            format!("paths * periods * candidates is {steps}; the limit is {MAX_STEPS}."),
        ));
    }
    Ok(Setup {
        entry,
        sigma,
        periods,
        volume: decimal("volume_per_period", &i.volume_per_period, true)?,
        capital: decimal("capital", &i.capital, false)?,
        depth: match &i.pool_depth {
            Some(d) => decimal("pool_depth", d, true)?,
            None => 0.0,
        },
        fee: fee_rate(i.fee_bps.unwrap_or(30))?,
        paths,
        widths,
        seed: u64::from(i.seed.unwrap_or(1)),
    })
}

fn validate(i: &OptimizeInput) -> ApiResult<JobPlan> {
    let s = setup(i)?;
    Ok(JobPlan {
        units: (s.paths * s.periods) as i64,
        uploads: Vec::new(),
    })
}

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1) with 53 bits.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / 9_007_199_254_740_992.0
    }
    /// Sum of twelve uniforms minus six.
    fn normal(&mut self) -> f64 {
        let mut s = 0.0;
        for _ in 0..12 {
            s += self.unit();
        }
        s - 6.0
    }
}

/// Totals of one candidate over all paths.
#[derive(Default)]
struct Totals {
    fees: f64,
    il: f64,
    in_range: f64,
    nets: Vec<f64>,
}

fn simulate(s: &Setup) -> Vec<(u32, f64, f64, Totals)> {
    let mut cands: Vec<(u32, f64, f64, Position, f64, Totals)> = s
        .widths
        .iter()
        .map(|w| {
            let f = f64::from(*w) / 10_000.0;
            let (lo, hi) = (s.entry * (1.0 - f), s.entry * (1.0 + f));
            let pos = Position::open(s.capital, s.entry, lo, hi);
            let share = fee_share(pos.l, s.depth, s.entry);
            (*w, lo, hi, pos, share, Totals::default())
        })
        .collect();
    let mut rng = Rng(s.seed);
    let mut counts = vec![0u64; cands.len()];
    for _ in 0..s.paths {
        counts.iter_mut().for_each(|c| *c = 0);
        let mut price = s.entry;
        for _ in 0..s.periods {
            let step = 1.0 + s.sigma * rng.normal();
            price *= step.max(1e-6);
            for (k, c) in cands.iter().enumerate() {
                if price >= c.1 && price <= c.2 {
                    counts[k] += 1;
                }
            }
        }
        for (k, c) in cands.iter_mut().enumerate() {
            let (x0, y0) = c.3.amounts(s.entry);
            let hold = x0 * price + y0;
            let il = c.3.value(price) - hold;
            let fees = counts[k] as f64 * (s.volume * s.fee * c.4);
            c.5.fees += fees;
            c.5.il += il;
            c.5.in_range += counts[k] as f64 / s.periods as f64;
            c.5.nets.push(fees + il);
        }
    }
    cands.into_iter().map(|c| (c.0, c.1, c.2, c.5)).collect()
}

fn candidate(paths: usize, w: u32, lo: f64, hi: f64, t: &mut Totals) -> (Candidate, f64) {
    let n = paths as f64;
    let (fees, il) = (t.fees / n, t.il / n);
    t.nets.sort_by(f64::total_cmp);
    let p5 = t.nets[((paths - 1) as f64 * 0.05) as usize];
    (
        Candidate {
            half_width_bps: w,
            lower: fx(lo),
            upper: fx(hi),
            expected_fees: fx(fees),
            expected_il: fx(il),
            expected_net: fx(fees + il),
            p5_net: fx(p5),
            time_in_range: fx(t.in_range / n),
        },
        fees + il,
    )
}

async fn run(input: OptimizeInput, _ctx: Ctx, io: Rc<dyn JobIo>) -> ApiResult<OptimizeOutput> {
    let s = setup(&input)?;
    io.progress(5).await;
    let results = simulate(&s);
    io.progress(90).await;
    let mut out = io.create_output("text/csv", "csv").await?;
    let mut csv = String::from(
        "half_width_bps,lower,upper,expected_fees,expected_il,expected_net,p5_net,time_in_range\n",
    );
    let mut best: Option<(Candidate, f64)> = None;
    for (w, lo, hi, mut t) in results {
        let (c, net) = candidate(s.paths, w, lo, hi, &mut t);
        csv += &format!(
            "{},{},{},{},{},{},{},{}\n",
            c.half_width_bps,
            c.lower,
            c.upper,
            c.expected_fees,
            c.expected_il,
            c.expected_net,
            c.p5_net,
            c.time_in_range
        );
        // The first of equal scores wins, so the narrowest range is preferred.
        if best.as_ref().is_none_or(|b| net > b.1) {
            best = Some((c, net));
        }
    }
    out.write(csv.as_bytes()).await?;
    out.finish(s.widths.len() as u64).await?;
    let (best, _) = best.ok_or_else(|| ApiError::internal("no candidate"))?;
    Ok(OptimizeOutput {
        summary: format!(
            "Best range {} to {} (+/-{} bps): expected fees {}, impermanent loss {}, net {}.",
            best.lower,
            best.upper,
            best.half_width_bps,
            best.expected_fees,
            best.expected_il,
            best.expected_net
        ),
        best,
        volatility: fx(s.sigma),
        start_price: fx(s.entry),
        paths: s.paths as u32,
        periods: s.periods as u32,
        candidates: s.widths.len() as u32,
        result_format: "csv".into(),
    })
}

pub fn optimize_v1() -> Api {
    Api::builder::<OptimizeInput, OptimizeOutput>("evm.lp.optimize", "1.0.0")
        .summary("Find the best range for a concentrated-liquidity position")
        .description("Simulates price paths from a volatility (or a price history), scores a set of ranges around the entry price on the same paths, and returns the range with the highest expected fees plus impermanent loss, with a CSV of every candidate. The simulation is seeded, so the same input and seed always give the same answer. Fees and the position follow the model described in `evm.lp.backtest`. Runs as a job: the call answers 202 with a job id.")
        .errors(&[
            &errors::INVALID_SERIES,
            &errors::WORK_TOO_LARGE,
        ])
        .vectors(include_str!("../../vectors/evm.lp.optimize.v1.json"))
        .job(validate, run)
}

#[cfg(test)]
mod tests;
