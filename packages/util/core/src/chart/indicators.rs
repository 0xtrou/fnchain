//! Moving averages and Bollinger bands over closing prices. Only basic float
//! arithmetic and `sqrt`, so native and wasm agree to the last bit.

pub fn sma(close: &[f64], period: usize) -> Vec<Option<f64>> {
    (0..close.len())
        .map(|i| {
            if i + 1 < period {
                return None;
            }
            let w = &close[i + 1 - period..=i];
            Some(w.iter().sum::<f64>() / period as f64)
        })
        .collect()
}

/// Exponential average seeded with the simple average of the first `period` closes.
pub fn ema(close: &[f64], period: usize) -> Vec<Option<f64>> {
    let k = 2.0 / (period as f64 + 1.0);
    let mut out = vec![None; close.len()];
    if close.len() < period {
        return out;
    }
    let mut prev = close[..period].iter().sum::<f64>() / period as f64;
    out[period - 1] = Some(prev);
    for i in period..close.len() {
        prev = close[i] * k + prev * (1.0 - k);
        out[i] = Some(prev);
    }
    out
}

/// Middle, upper and lower band: SMA and population standard deviation.
pub type Bands = (Vec<Option<f64>>, Vec<Option<f64>>, Vec<Option<f64>>);

pub fn bollinger(close: &[f64], period: usize, mult: f64) -> Bands {
    let mid = sma(close, period);
    let mut up = vec![None; close.len()];
    let mut lo = vec![None; close.len()];
    for i in 0..close.len() {
        if let Some(m) = mid[i] {
            let w = &close[i + 1 - period..=i];
            let var = w.iter().map(|c| (c - m) * (c - m)).sum::<f64>() / period as f64;
            let sd = var.sqrt();
            up[i] = Some(m + mult * sd);
            lo[i] = Some(m - mult * sd);
        }
    }
    (mid, up, lo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages() {
        let c = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(
            sma(&c, 3),
            vec![None, None, Some(2.0), Some(3.0), Some(4.0)]
        );
        let e = ema(&c, 3);
        assert_eq!(e[2], Some(2.0));
        assert_eq!(e[3], Some(3.0));
        assert_eq!(e[4], Some(4.0));
        let (m, u, l) = bollinger(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0], 8, 2.0);
        assert_eq!(m[7], Some(5.0));
        assert_eq!(u[7], Some(9.0));
        assert_eq!(l[7], Some(1.0));
    }
}
