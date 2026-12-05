//! Latency histogram. Hours and days keep one per component so that p50 and
//! p95 can be merged across any window. A percentile is reported as the upper
//! edge of its bucket: exact to 10 ms below 500 ms, 50 ms below 2 s, 250 ms
//! below 10 s.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hist {
    counts: BTreeMap<u16, u32>,
}

const LAST: u16 = 112;

pub fn bucket(ms: u32) -> u16 {
    match ms {
        0..500 => (ms / 10) as u16,
        500..2_000 => 50 + ((ms - 500) / 50) as u16,
        2_000..10_000 => 80 + ((ms - 2_000) / 250) as u16,
        _ => LAST,
    }
}

/// The largest latency a bucket holds, rounded up to its edge.
pub fn upper(b: u16) -> u32 {
    let b = u32::from(b.min(LAST));
    match b {
        0..50 => (b + 1) * 10,
        50..80 => 500 + (b - 49) * 50,
        _ => (2_000 + (b - 79) * 250).min(10_000),
    }
}

impl Hist {
    pub fn add(&mut self, ms: u32) {
        *self.counts.entry(bucket(ms)).or_insert(0) += 1;
    }

    pub fn merge(&mut self, other: &Hist) {
        for (b, n) in &other.counts {
            *self.counts.entry(*b).or_insert(0) += n;
        }
    }

    pub fn len(&self) -> u64 {
        self.counts.values().map(|n| u64::from(*n)).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// Nearest-rank percentile, `permille` in 1..=1000.
    pub fn percentile(&self, permille: u64) -> Option<u32> {
        let n = self.len();
        if n == 0 {
            return None;
        }
        let rank = (n * permille).div_ceil(1000).max(1);
        let mut seen = 0;
        for (b, c) in &self.counts {
            seen += u64::from(*c);
            if seen >= rank {
                return Some(upper(*b));
            }
        }
        None
    }

    /// `bucket:count,bucket:count`, the `lat` column.
    pub fn encode(&self) -> String {
        let parts: Vec<String> = self
            .counts
            .iter()
            .map(|(b, n)| format!("{b}:{n}"))
            .collect();
        parts.join(",")
    }

    pub fn decode(s: &str) -> Result<Hist, String> {
        let mut h = Hist::default();
        for part in s.split(',').filter(|p| !p.is_empty()) {
            let (b, n) = part
                .split_once(':')
                .ok_or_else(|| format!("bad histogram part {part}"))?;
            let b: u16 = b.parse().map_err(|_| format!("bad bucket {b}"))?;
            let n: u32 = n.parse().map_err(|_| format!("bad count {n}"))?;
            if b > LAST {
                return Err(format!("bucket {b} out of range"));
            }
            *h.counts.entry(b).or_insert(0) += n;
        }
        Ok(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_cover_every_latency_and_edges_hold_their_values() {
        for ms in [0, 9, 10, 499, 500, 549, 1_999, 2_000, 9_999, 10_000, 60_000] {
            let b = bucket(ms);
            assert!(upper(b) >= ms.min(10_000), "{ms} -> {b} -> {}", upper(b));
            if b > 0 {
                assert!(upper(b - 1) <= ms, "{ms} below bucket {b}");
            }
        }
        assert_eq!(upper(bucket(42)), 50);
        assert_eq!(upper(bucket(520)), 550);
        assert_eq!(upper(bucket(2_100)), 2_250);
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let mut h = Hist::default();
        for ms in [12, 15, 18, 22, 25, 31, 40, 44, 90, 700] {
            h.add(ms);
        }
        assert_eq!(h.percentile(500), Some(30));
        assert_eq!(h.percentile(950), Some(750));
        assert_eq!(Hist::default().percentile(500), None);
    }

    #[test]
    fn encode_merge_decode() {
        let mut a = Hist::default();
        a.add(5);
        a.add(5);
        a.add(1_200);
        let mut b = Hist::decode(&a.encode()).expect("decode");
        assert_eq!(a.encode(), "0:2,64:1");
        b.merge(&a);
        assert_eq!(b.len(), 6);
        assert!(Hist::decode("x").is_err());
        assert!(Hist::decode("999:1").is_err());
        assert_eq!(Hist::decode(""), Ok(Hist::default()));
    }
}
