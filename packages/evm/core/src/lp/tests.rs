use super::*;
use snapfzz_shared_engine::MemIo;

fn series(points: &[(&str, &str)]) -> Vec<Point> {
    points
        .iter()
        .map(|(p, v)| Point {
            price: (*p).into(),
            volume: (*v).into(),
        })
        .collect()
}

fn input(points: &[(&str, &str)], lower: &str, upper: &str) -> BacktestInput {
    BacktestInput {
        series: series(points),
        lower: lower.into(),
        upper: upper.into(),
        capital: "1000".into(),
        fee_bps: None,
        pool_depth: None,
    }
}

fn backtest(i: BacktestInput) -> ApiResult<(BacktestOutput, MemIo)> {
    let io = MemIo::new();
    let out = futures::executor::block_on(run(i, Ctx::pure(), Rc::new(io.clone())))?;
    Ok((out, io))
}

fn num(s: &str) -> f64 {
    s.parse().unwrap()
}

#[test]
fn the_position_is_worth_its_capital_at_entry() {
    for (entry, lo, hi) in [
        (100.0, 80.0, 125.0),
        (100.0, 100.0, 150.0),
        (100.0, 50.0, 100.0),
    ] {
        let p = Position::open(1000.0, entry, lo, hi);
        assert!((p.value(entry) - 1000.0).abs() < 1e-9, "{lo}-{hi}");
    }
}

#[test]
fn value_is_continuous_at_the_edges_of_the_range() {
    let p = Position::open(1000.0, 100.0, 80.0, 125.0);
    let eps = 1e-7;
    for edge in [80.0, 125.0] {
        assert!((p.value(edge - eps) - p.value(edge + eps)).abs() < 1e-3);
    }
    // Below the range it is all token0, above it all token1.
    assert_eq!(p.amounts(10.0).1, 0.0);
    assert_eq!(p.amounts(1000.0).0, 0.0);
}

#[test]
fn a_very_wide_range_matches_the_constant_product_loss() {
    // Full range: value / hold = 2 sqrt(r) / (1 + r) for a price ratio r (Uniswap v2).
    for r in [0.25f64, 0.5, 2.0, 4.0, 10.0] {
        let price = (100.0 * r).to_string();
        let (out, _) = backtest(input(
            &[("100", "0"), (&price, "0")],
            "0.000000000001",
            "100000000000000",
        ))
        .unwrap();
        let want = 2.0 * r.sqrt() / (1.0 + r) - 1.0;
        assert!(
            (num(&out.impermanent_loss_ratio) - want).abs() < 1e-5,
            "r={r}: {} vs {want}",
            out.impermanent_loss_ratio
        );
    }
}

#[test]
fn fees_are_volume_times_fee_while_in_range() {
    // Alone in the pool (share 1): 30 bps of the volume of the periods in range.
    let pts = [
        ("100", "0"),
        ("101", "1000"),
        ("99", "2000"),
        ("150", "5000"),
    ];
    let (out, io) = backtest(input(&pts, "90", "110")).unwrap();
    assert_eq!(out.periods, 3);
    assert_eq!(out.periods_in_range, 2);
    assert_eq!(out.fees_earned, "9.00000000");
    assert_eq!(out.time_in_range, "0.66666667");
    // Above the range everything is token1.
    assert_eq!(out.final_token0, "0.00000000");
    let csv = String::from_utf8(io.file().unwrap().bytes).unwrap();
    assert_eq!(csv.lines().count(), 5);
    assert!(csv.starts_with("period,price,in_range,position_value,hold_value,fees_cumulative\n"));
}

#[test]
fn other_liquidity_dilutes_the_fees() {
    let pts = [("100", "0"), ("100", "10000")];
    let alone = backtest(input(&pts, "90", "110")).unwrap().0;
    let mut shared = input(&pts, "90", "110");
    shared.pool_depth = Some("1000".into());
    let shared = backtest(shared).unwrap().0;
    assert!(num(&shared.fees_earned) < num(&alone.fees_earned));
    assert!(num(&shared.fees_earned) > 0.0);
}

#[test]
fn a_narrower_range_earns_more_of_the_same_fees() {
    let pts = [("100", "0"), ("100", "10000")];
    let mut wide = input(&pts, "50", "200");
    let mut narrow = input(&pts, "95", "105");
    wide.pool_depth = Some("100000".into());
    narrow.pool_depth = Some("100000".into());
    let (w, n) = (backtest(wide).unwrap().0, backtest(narrow).unwrap().0);
    assert!(num(&n.fees_earned) > num(&w.fees_earned));
}

#[test]
fn net_numbers_add_up() {
    let pts = [("100", "0"), ("104", "500"), ("97", "800"), ("108", "100")];
    let (o, _) = backtest(input(&pts, "90", "120")).unwrap();
    let net = num(&o.final_value) + num(&o.fees_earned) - num(&o.capital);
    assert!((net - num(&o.net_pnl)).abs() < 2e-8);
    let vs = num(&o.final_value) + num(&o.fees_earned) - num(&o.hold_value);
    assert!((vs - num(&o.net_vs_hold)).abs() < 2e-8);
    assert!(num(&o.impermanent_loss) <= 0.0);
}

#[test]
fn bad_input_is_refused_with_its_own_code() {
    let ok = [("100", "0"), ("101", "5")];
    let code = |i: BacktestInput| validate(&i).unwrap_err().code();
    assert_eq!(code(input(&ok, "110", "90")), "evm.invalid_range");
    assert_eq!(code(input(&ok, "0", "90")), "evm.invalid_series");
    assert_eq!(code(input(&ok[..1], "90", "110")), "evm.invalid_series");
    assert_eq!(
        code(input(&[("100", "0"), ("-1", "5")], "90", "110")),
        "evm.invalid_series"
    );
    assert_eq!(
        code(input(&[("100", "0"), ("1e3", "5")], "90", "110")),
        "evm.invalid_series"
    );
    assert_eq!(
        code(input(&[("100", "0"), ("101", "x")], "90", "110")),
        "evm.invalid_series"
    );
    let mut fee = input(&ok, "90", "110");
    fee.fee_bps = Some(10_001);
    assert_eq!(code(fee), "invalid_input");
    let mut cap = input(&ok, "90", "110");
    cap.capital = "0".into();
    assert_eq!(code(cap), "evm.invalid_series");
}

#[test]
fn a_long_series_runs() {
    let pts: Vec<Point> = (0..MAX_POINTS)
        .map(|i| Point {
            price: format!("{}", 100 + (i % 7)),
            volume: "10".into(),
        })
        .collect();
    let i = BacktestInput {
        series: pts,
        lower: "95".into(),
        upper: "110".into(),
        capital: "1000".into(),
        fee_bps: Some(5),
        pool_depth: Some("50000".into()),
    };
    let (o, io) = backtest(i).unwrap();
    assert_eq!(o.periods, MAX_POINTS as u64 - 1);
    assert_eq!(io.file().unwrap().rows, MAX_POINTS as u64);
}

#[test]
fn decimals_and_formatting() {
    assert_eq!(fx(-0.0), "0.00000000");
    assert_eq!(fx(-1e-12), "0.00000000");
    assert_eq!(fx(-1.5), "-1.50000000");
    assert!(decimal("x", "1.", false).is_err());
    assert!(decimal("x", ".5", false).is_err());
    assert!(decimal("x", "0", true).is_ok());
    assert!(decimal("x", "0", false).is_err());
}
