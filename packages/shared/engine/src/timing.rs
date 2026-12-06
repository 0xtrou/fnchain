//! Wall time of every golden vector, for deciding which APIs are too heavy for a Worker
//! (the Workers Free plan gives about 10 ms of CPU per invocation, MEM-045, ADR-045).

use crate::verify::run_vector;
use crate::{Api, Engine};
use serde_json::Value;
use std::time::Instant;

/// Milliseconds one API version took over its vectors, `runs` times each.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
    pub api: String,
    pub vectors: usize,
    pub median_ms: f64,
    /// The median of the slowest vector: what one big input costs, without one noisy run.
    pub worst_median_ms: f64,
    pub max_ms: f64,
}

fn median(sorted: &[f64]) -> f64 {
    match sorted.len() {
        0 => 0.0,
        n if n % 2 == 1 => sorted[n / 2],
        n => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    }
}

fn time_api(api: &Api, runs: usize, extra: &dyn Fn(&str) -> Vec<Value>) -> Timing {
    let mut vectors: Vec<Value> = api.examples();
    vectors.extend(extra(&api.tag()));
    let mut samples = Vec::new();
    let mut medians = Vec::new();
    for v in &vectors {
        let mut own = Vec::new();
        for _ in 0..runs.max(1) {
            let started = Instant::now();
            let _ = run_vector(api, v);
            own.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        own.sort_by(f64::total_cmp);
        medians.push(median(&own));
        samples.extend(own);
    }
    samples.sort_by(f64::total_cmp);
    Timing {
        api: api.tag(),
        vectors: vectors.len(),
        median_ms: median(&samples),
        worst_median_ms: medians.iter().copied().fold(0.0, f64::max),
        max_ms: samples.last().copied().unwrap_or(0.0),
    }
}

/// Run every vector of every API `runs` times and report the median and the slowest run per API.
/// `extra` adds vectors for an API tag (`id@semver`), for inputs near the documented limits.
pub fn time_vectors(
    engine: &Engine,
    runs: usize,
    extra: &dyn Fn(&str) -> Vec<Value>,
) -> Vec<Timing> {
    engine
        .apis()
        .map(|api| time_api(api, runs, extra))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::median;

    #[test]
    fn median_of_odd_and_even_counts() {
        assert_eq!(median(&[]), 0.0);
        assert_eq!(median(&[3.0]), 3.0);
        assert_eq!(median(&[1.0, 2.0, 9.0]), 2.0);
        assert_eq!(median(&[1.0, 3.0]), 2.0);
    }
}
