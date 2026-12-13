//! Drawing the chart: Binance colours, grid, candles, indicators, volume and axes.

use super::C;
use super::indicators::{bollinger, ema, sma};
use crate::time;
use fnchain_shared_render::brand;
use fnchain_shared_render::fmt::{fixed, fixed_grouped};
use fnchain_shared_render::svg::{Paint, Svg, Text, n};

pub struct Cfg {
    pub symbol: String,
    pub interval: String,
    pub dark: bool,
    pub width: u32,
    pub height: u32,
    pub decimals: Option<usize>,
    pub sma: Vec<usize>,
    pub ema: Vec<usize>,
    pub bollinger: bool,
    pub volume: bool,
    pub white_label: bool,
    pub brand: Option<String>,
}

struct Pal {
    bg: &'static str,
    grid: &'static str,
    axis: &'static str,
    strong: &'static str,
    up: &'static str,
    down: &'static str,
}

const SMA_COLORS: [&str; 4] = ["#F0B90B", "#E86EF5", "#8A63FF", "#4DA3FF"];
const EMA_COLORS: [&str; 4] = ["#26C6DA", "#FFA726", "#9CCC65", "#EF5350"];
const BAND: &str = "#7C8CF8";

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: "#0B0E11",
            grid: "#2B3139",
            axis: "#848E9C",
            strong: "#EAECEF",
            up: "#0ECB81",
            down: "#F6465D",
        }
    } else {
        Pal {
            bg: "#FFFFFF",
            grid: "#EAECEF",
            axis: "#707A8A",
            strong: "#1E2329",
            up: "#0ECB81",
            down: "#F6465D",
        }
    }
}

/// A step of 1, 2, 5 or 10 times a power of ten, near `raw`. Loops instead of
/// `log10`/`powf` so the result is identical on every platform.
fn nice_step(raw: f64) -> f64 {
    let mut mag = 1.0;
    while raw / mag >= 10.0 {
        mag *= 10.0;
    }
    while raw / mag < 1.0 {
        mag /= 10.0;
    }
    let f = raw / mag;
    let m = if f < 1.5 {
        1.0
    } else if f < 3.0 {
        2.0
    } else if f < 7.0 {
        5.0
    } else {
        10.0
    };
    m * mag
}

fn decimals_for(hi: f64, step: f64, forced: Option<usize>) -> usize {
    if let Some(d) = forced {
        return d;
    }
    let base = if hi >= 1.0 {
        2
    } else if hi >= 0.1 {
        4
    } else if hi >= 0.001 {
        6
    } else {
        8
    };
    let mut need = 0;
    let mut scaled = step;
    while need < 10 && (scaled - scaled.round()).abs() > 1e-9 {
        scaled *= 10.0;
        need += 1;
    }
    base.max(need)
}

fn short_volume(v: f64) -> String {
    if v >= 1e9 {
        format!("{}B", fixed(v / 1e9, 2))
    } else if v >= 1e6 {
        format!("{}M", fixed(v / 1e6, 2))
    } else if v >= 1e3 {
        format!("{}K", fixed(v / 1e3, 2))
    } else {
        fixed(v, 2)
    }
}

fn pct(v: f64) -> String {
    format!("{}{}%", if v >= 0.0 { "+" } else { "" }, fixed(v, 2))
}

fn path_of(points: &[(f64, f64)]) -> String {
    let mut d = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&n(*x));
        d.push(' ');
        d.push_str(&n(*y));
    }
    d
}

pub fn draw(cs: &[C], cfg: &Cfg) -> (String, String) {
    let p = pal(cfg.dark);
    let (w, h) = (f64::from(cfg.width), f64::from(cfg.height));
    let mut svg = Svg::new(cfg.width, cfg.height);
    svg.rect(0.0, 0.0, w, h, 0.0, Paint::fill(p.bg));

    // Layout.
    let (x0, x1) = (16.0, w - 76.0);
    let head = 78.0;
    let strip = !cfg.white_label || cfg.brand.is_some();
    let disc_h = brand::disclaimer_height(w - 32.0, 11.0);
    let foot = (if strip { 40.0 } else { 8.0 }) + disc_h + 6.0;
    let bottom = h - foot - 26.0;
    let has_vol = cfg.volume && cs.iter().any(|c| c.v.is_some());
    let vol_h = if has_vol { (bottom - head) * 0.2 } else { 0.0 };
    let gap = if has_vol { 10.0 } else { 0.0 };
    let (p_top, p_bot) = (head, bottom - vol_h - gap);
    let (v_top, v_bot) = (bottom - vol_h, bottom);

    // Indicators.
    let close: Vec<f64> = cs.iter().map(|c| c.c).collect();
    let smas: Vec<Vec<Option<f64>>> = cfg.sma.iter().map(|&k| sma(&close, k)).collect();
    let emas: Vec<Vec<Option<f64>>> = cfg.ema.iter().map(|&k| ema(&close, k)).collect();
    let bands = cfg.bollinger.then(|| bollinger(&close, 20, 2.0));

    // Price range.
    let c_lo = cs.iter().map(|c| c.l).fold(f64::MAX, f64::min);
    let c_hi = cs.iter().map(|c| c.h).fold(0.0, f64::max);
    let (mut lo, mut hi) = (c_lo, c_hi);
    if let Some((_, up, low)) = &bands {
        for v in up.iter().flatten() {
            hi = hi.max(*v);
        }
        for v in low.iter().flatten() {
            lo = lo.min(*v);
        }
    }
    let pad = if hi > lo {
        (hi - lo) * 0.08
    } else {
        hi.max(1.0) * 0.01
    };
    let (lo_p, hi_p) = ((lo - pad).max(0.0), hi + pad);
    let y_of = |v: f64| p_top + (hi_p - v) / (hi_p - lo_p) * (p_bot - p_top);
    let step = nice_step((hi_p - lo_p) / 6.0);
    let dp = decimals_for(hi, step, cfg.decimals);

    let n_c = cs.len() as f64;
    let slot = (x1 - x0 - 8.0) / n_c;
    let cx = |i: usize| x0 + 4.0 + (i as f64 + 0.5) * slot;
    let body_w = (slot * 0.7).floor().max(1.0);

    // Horizontal grid and price axis.
    let mut tick = (lo_p / step).ceil() * step;
    while tick <= hi_p {
        let y = y_of(tick);
        svg.line(x0, y, x1, y, p.grid, 1.0);
        svg.text(
            x1 + 10.0,
            y + 4.0,
            &fixed_grouped(tick, dp),
            Text::new(11.0, 400, p.axis),
        );
        tick += step;
    }

    // Time axis and vertical grid.
    let every = ((100.0 / slot).ceil() as usize).max(1);
    let intraday = cs.windows(2).map(|w| w[1].t - w[0].t).min().unwrap_or(0) < 86_400_000;
    let mut prev_day = None;
    for i in (every / 2..cs.len()).step_by(every) {
        let x = cx(i);
        svg.line(x, p_top, x, bottom, p.grid, 1.0);
        let (y, mo, d, _, _) = time::civil(cs[i].t);
        let day = (y, mo, d);
        let new_day = prev_day.is_none_or(|p| p != day);
        prev_day = Some(day);
        let label = if intraday && !new_day {
            time::hour_minute(cs[i].t)
        } else {
            time::month_day(cs[i].t)
        };
        svg.text(
            x,
            bottom + 18.0,
            &label,
            Text::new(11.0, 400, p.axis).middle(),
        );
    }

    // Watermark.
    if !cfg.white_label {
        svg.group("opacity=\"0.06\"");
        brand::links(
            &mut svg,
            (x0 + x1) / 2.0 - 70.0,
            (p_top + p_bot) / 2.0 - 70.0,
            140.0,
            brand::ACCENT,
        );
        svg.end();
    }

    // Bollinger bands under the candles.
    if let Some((mid, up, low)) = &bands {
        let pts = |s: &[Option<f64>]| -> Vec<(f64, f64)> {
            s.iter()
                .enumerate()
                .filter_map(|(i, v)| v.map(|v| (cx(i), y_of(v))))
                .collect()
        };
        let (u, l) = (pts(up), pts(low));
        if !u.is_empty() {
            let mut area = path_of(&u);
            for (x, y) in l.iter().rev() {
                area.push_str(&format!("L{} {}", n(*x), n(*y)));
            }
            area.push('Z');
            svg.path(&area, Paint::fill(BAND).opacity(0.08));
            svg.path(&path_of(&u), Paint::stroke(BAND, 1.0));
            svg.path(&path_of(&l), Paint::stroke(BAND, 1.0));
            svg.path(&path_of(&pts(mid)), Paint::stroke(BAND, 1.0).opacity(0.7));
        }
    }

    // Candles: one path per colour for wicks and one for bodies.
    let (mut wu, mut wd, mut bu, mut bd) =
        (String::new(), String::new(), String::new(), String::new());
    for (i, c) in cs.iter().enumerate() {
        let up = c.c >= c.o;
        let x = cx(i);
        let wick = format!("M{} {}V{}", n(x), n(y_of(c.h)), n(y_of(c.l)));
        let (top, bot) = (y_of(c.o.max(c.c)), y_of(c.o.min(c.c)));
        let bh = (bot - top).max(1.0);
        let body = format!(
            "M{} {}h{}v{}h-{}z",
            n(x - body_w / 2.0),
            n(top),
            n(body_w),
            n(bh),
            n(body_w)
        );
        if up {
            wu.push_str(&wick);
            bu.push_str(&body);
        } else {
            wd.push_str(&wick);
            bd.push_str(&body);
        }
    }
    for (d, color, stroke) in [
        (&wu, p.up, true),
        (&wd, p.down, true),
        (&bu, p.up, false),
        (&bd, p.down, false),
    ] {
        if d.is_empty() {
            continue;
        }
        svg.path(
            d,
            if stroke {
                Paint::stroke(color, 1.0)
            } else {
                Paint::fill(color)
            },
        );
    }

    // Moving averages.
    let line = |svg: &mut Svg, s: &[Option<f64>], color: &str| {
        let pts: Vec<(f64, f64)> = s
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.map(|v| (cx(i), y_of(v))))
            .collect();
        if pts.len() > 1 {
            svg.path(&path_of(&pts), Paint::stroke(color, 1.2));
        }
    };
    for (s, c) in smas.iter().zip(SMA_COLORS) {
        line(&mut svg, s, c);
    }
    for (s, c) in emas.iter().zip(EMA_COLORS) {
        line(&mut svg, s, c);
    }

    // Highest and lowest price marks.
    let mark = |svg: &mut Svg, i: usize, v: f64| {
        let (x, y) = (cx(i), y_of(v));
        let label = fixed_grouped(v, dp);
        if x > (x0 + x1) / 2.0 {
            svg.line(x - 14.0, y, x - 4.0, y, p.axis, 1.0);
            svg.text(
                x - 18.0,
                y + 4.0,
                &label,
                Text::new(11.0, 400, p.strong).end(),
            );
        } else {
            svg.line(x + 4.0, y, x + 14.0, y, p.axis, 1.0);
            svg.text(x + 18.0, y + 4.0, &label, Text::new(11.0, 400, p.strong));
        }
    };
    let hi_i = cs.iter().position(|c| c.h == c_hi).unwrap_or(0);
    let lo_i = cs.iter().position(|c| c.l == c_lo).unwrap_or(0);
    mark(&mut svg, hi_i, cs[hi_i].h);
    mark(&mut svg, lo_i, cs[lo_i].l);

    // Last price line and tag.
    let last = cs[cs.len() - 1];
    let tag_color = if last.c >= last.o { p.up } else { p.down };
    let ly = y_of(last.c);
    svg.line_dash(x0, ly, x1, ly, tag_color, 1.0, Some("3 3"));
    svg.rect(x1 + 2.0, ly - 10.0, 72.0, 20.0, 3.0, Paint::fill(tag_color));
    svg.text(
        x1 + 8.0,
        ly + 4.0,
        &fixed_grouped(last.c, dp),
        Text::new(11.0, 600, "#FFFFFF"),
    );

    // Volume pane.
    if has_vol {
        let vmax = cs
            .iter()
            .filter_map(|c| c.v)
            .fold(0.0, f64::max)
            .max(f64::MIN_POSITIVE)
            * 1.1;
        let (mut vu, mut vd) = (String::new(), String::new());
        for (i, c) in cs.iter().enumerate() {
            let v = c.v.unwrap_or(0.0);
            let bar_h = (v / vmax * (v_bot - v_top)).max(if v > 0.0 { 1.0 } else { 0.0 });
            let d = format!(
                "M{} {}h{}v{}h-{}z",
                n(cx(i) - body_w / 2.0),
                n(v_bot - bar_h),
                n(body_w),
                n(bar_h),
                n(body_w)
            );
            if c.c >= c.o {
                vu.push_str(&d)
            } else {
                vd.push_str(&d)
            }
        }
        svg.path(&vu, Paint::fill(p.up).opacity(0.6));
        svg.path(&vd, Paint::fill(p.down).opacity(0.6));
        svg.text(
            x1 + 10.0,
            v_top + 12.0,
            &short_volume(vmax / 1.1),
            Text::new(11.0, 400, p.axis),
        );
        svg.spans(
            x0 + 4.0,
            v_top + 14.0,
            &[
                ("Volume".to_string(), p.axis),
                (short_volume(last.v.unwrap_or(0.0)), tag_color),
            ],
            6.0,
            Text::new(11.0, 400, p.axis),
        );
    }

    // Header: symbol, last candle, indicator legend.
    let interval = cfg.interval.to_uppercase();
    let mut title = vec![(cfg.symbol.clone(), p.strong)];
    if !interval.is_empty() {
        title.push((interval, p.axis));
    }
    svg.spans(x0 + 2.0, 28.0, &title, 10.0, Text::new(17.0, 700, p.strong));
    let change = if last.o > 0.0 {
        (last.c - last.o) / last.o * 100.0
    } else {
        0.0
    };
    let amp = if last.l > 0.0 {
        (last.h - last.l) / last.l * 100.0
    } else {
        0.0
    };
    let (o, hh, l, c) = (
        fixed_grouped(last.o, dp),
        fixed_grouped(last.h, dp),
        fixed_grouped(last.l, dp),
        fixed_grouped(last.c, dp),
    );
    let ohlc: Vec<(String, &str)> = vec![
        ("O".into(), p.axis),
        (o, tag_color),
        ("H".into(), p.axis),
        (hh, tag_color),
        ("L".into(), p.axis),
        (l, tag_color),
        ("C".into(), p.axis),
        (c, tag_color),
        (pct(change), tag_color),
        ("Amp".into(), p.axis),
        (format!("{}%", fixed(amp, 2)), tag_color),
    ];
    svg.spans(x0 + 2.0, 50.0, &ohlc, 6.0, Text::new(12.0, 400, p.axis));
    let mut legend: Vec<(String, &str)> = Vec::new();
    for ((s, k), col) in smas.iter().zip(&cfg.sma).zip(SMA_COLORS) {
        if let Some(v) = s.last().copied().flatten() {
            legend.push((format!("MA({k}) {}", fixed_grouped(v, dp)), col));
        }
    }
    for ((s, k), col) in emas.iter().zip(&cfg.ema).zip(EMA_COLORS) {
        if let Some(v) = s.last().copied().flatten() {
            legend.push((format!("EMA({k}) {}", fixed_grouped(v, dp)), col));
        }
    }
    if let Some((mid, _, _)) = &bands
        && let Some(v) = mid.last().copied().flatten()
    {
        legend.push((format!("BOLL(20, 2) {}", fixed_grouped(v, dp)), BAND));
    }
    if !legend.is_empty() {
        svg.spans(x0 + 2.0, 68.0, &legend, 14.0, Text::new(12.0, 400, p.axis));
    }

    // Footer.
    if strip {
        brand::footer(
            &mut svg,
            x0 + 2.0,
            w - 18.0,
            h - 14.0 - disc_h - 6.0,
            cfg.dark,
            cfg.white_label,
            cfg.brand.as_deref(),
        );
    }

    brand::disclaimer(&mut svg, w / 2.0, h - 10.0, w - 32.0, 11.0, p.axis);

    let alt = format!(
        "{} {} candlestick chart: {} candles from {} to {}, last close {}.",
        cfg.symbol,
        cfg.interval,
        cs.len(),
        time::date_long(cs[0].t),
        time::date_long(last.t),
        fixed_grouped(last.c, dp)
    );
    (svg.finish(), alt.replace("  ", " "))
}
