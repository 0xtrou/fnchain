use super::*;
use fnchain_shared_engine::MemIo;

fn base() -> OptimizeInput {
    OptimizeInput {
        start_price: Some("2000".into()),
        volatility: Some("0.02".into()),
        prices: None,
        periods: 30,
        volume_per_period: "50000".into(),
        capital: "10000".into(),
        pool_depth: Some("2000000".into()),
        fee_bps: None,
        paths: Some(200),
        half_widths_bps: None,
        seed: Some(7),
    }
}

fn optimize(i: OptimizeInput) -> ApiResult<(OptimizeOutput, MemIo)> {
    let io = MemIo::new();
    let out = futures::executor::block_on(run(i, Ctx::pure(), Rc::new(io.clone())))?;
    Ok((out, io))
}

fn num(s: &str) -> f64 {
    s.parse().unwrap()
}

#[test]
fn the_same_seed_gives_the_same_answer_and_another_seed_does_not() {
    let (a, fa) = optimize(base()).unwrap();
    let (b, fb) = optimize(base()).unwrap();
    assert_eq!(a.summary, b.summary);
    assert_eq!(fa.file().unwrap().bytes, fb.file().unwrap().bytes);
    let mut other = base();
    other.seed = Some(8);
    let (_, fc) = optimize(other).unwrap();
    assert_ne!(fa.file().unwrap().bytes, fc.file().unwrap().bytes);
}

#[test]
fn the_random_draws_are_standard_normal() {
    let mut r = Rng(42);
    let n = 200_000;
    let xs: Vec<f64> = (0..n).map(|_| r.normal()).collect();
    let mean = xs.iter().sum::<f64>() / n as f64;
    let var = xs.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n as f64;
    assert!(mean.abs() < 0.01, "mean {mean}");
    assert!((var - 1.0).abs() < 0.02, "variance {var}");
    assert!(xs.iter().all(|x| x.abs() <= 6.0));
}

#[test]
fn a_calm_market_favours_the_narrowest_range() {
    let mut i = base();
    i.volatility = Some("0.0005".into());
    let (o, _) = optimize(i).unwrap();
    assert_eq!(o.best.half_width_bps, 100);
    assert_eq!(o.best.time_in_range, "1.00000000");
}

#[test]
fn a_wild_market_favours_a_wider_range_than_a_calm_one() {
    let width = |vol: &str| {
        let mut i = base();
        i.volatility = Some(vol.into());
        i.periods = 90;
        optimize(i).unwrap().0.best.half_width_bps
    };
    assert!(
        width("0.08") > width("0.004"),
        "{} vs {}",
        width("0.08"),
        width("0.004")
    );
}

#[test]
fn the_csv_lists_every_candidate_and_the_best_is_in_it() {
    let (o, io) = optimize(base()).unwrap();
    let f = io.file().unwrap();
    assert_eq!(f.rows, 10);
    let csv = String::from_utf8(f.bytes).unwrap();
    assert_eq!(csv.lines().count(), 11);
    let nets: Vec<f64> = csv
        .lines()
        .skip(1)
        .map(|l| num(l.split(',').nth(5).unwrap()))
        .collect();
    let best = nets.iter().cloned().fold(f64::MIN, f64::max);
    assert!((best - num(&o.best.expected_net)).abs() < 1e-8);
    assert!(csv.contains(&format!(
        "{},{},{}",
        o.best.half_width_bps, o.best.lower, o.best.upper
    )));
}

#[test]
fn the_net_result_is_fees_plus_loss_and_the_loss_is_not_positive() {
    let (o, _) = optimize(base()).unwrap();
    let b = &o.best;
    assert!((num(&b.expected_fees) + num(&b.expected_il) - num(&b.expected_net)).abs() < 2e-8);
    assert!(num(&b.expected_il) <= 0.0);
    assert!(num(&b.p5_net) <= num(&b.expected_net) + 1e-9);
}

#[test]
fn volatility_is_estimated_from_a_price_history() {
    let mut i = base();
    i.volatility = None;
    i.start_price = None;
    i.prices = Some(
        ["100", "102", "99", "101", "104"]
            .map(String::from)
            .to_vec(),
    );
    let s = setup(&i).unwrap();
    let r: [f64; 4] = [
        0.02,
        99.0 / 102.0 - 1.0,
        101.0 / 99.0 - 1.0,
        104.0 / 101.0 - 1.0,
    ];
    let mean = r.iter().sum::<f64>() / 4.0;
    let var = r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 3.0;
    assert!((s.sigma - var.sqrt()).abs() < 1e-12);
    assert_eq!(s.entry, 104.0);
}

#[test]
fn bad_input_is_refused() {
    let code = |f: fn(&mut OptimizeInput)| {
        let mut i = base();
        f(&mut i);
        validate(&i).unwrap_err().code()
    };
    assert_eq!(
        code(|i| i.prices = Some(vec!["1".into(); 5])),
        "invalid_input"
    );
    assert_eq!(code(|i| i.volatility = None), "invalid_input");
    assert_eq!(code(|i| i.volatility = Some("1.5".into())), "invalid_input");
    assert_eq!(code(|i| i.periods = 0), "invalid_input");
    assert_eq!(code(|i| i.paths = Some(10_001)), "invalid_input");
    assert_eq!(
        code(|i| i.half_widths_bps = Some(vec![10_000])),
        "invalid_input"
    );
    assert_eq!(
        code(|i| i.start_price = Some("0".into())),
        "evm.invalid_series"
    );
    assert_eq!(
        code(|i| {
            i.paths = Some(10_000);
            i.periods = 10_000;
            i.half_widths_bps = Some(vec![100, 200, 300]);
        }),
        "evm.work_too_large"
    );
    // A flat history has no volatility to simulate.
    assert_eq!(
        code(|i| {
            i.volatility = None;
            i.prices = Some(vec!["5".into(); 4]);
        }),
        "evm.invalid_series"
    );
}
