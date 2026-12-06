//! The PnL card: 1200 by 630, a hero return, realized PnL, a price path and a metrics bar.

use super::{Card, Side};
use crate::time;
use snapfzz_shared_render::brand::{self, backdrop};
use snapfzz_shared_render::fmt::{fixed_grouped, group};
use snapfzz_shared_render::raster::text_width;
use snapfzz_shared_render::svg::{Paint, Svg, Text};

pub const W: u32 = 1200;
pub const H: u32 = 630;

const TOKEN_COLORS: [&str; 6] = [
    "#627EEA", "#9945FF", "#F7931A", "#26A17B", "#E84142", "#0098EA",
];

struct Pal {
    ink: &'static str,
    muted: &'static str,
    faint: &'static str,
    surface: &'static str,
    line: &'static str,
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            ink: "#FFFFFF",
            muted: "#A1A1A1",
            faint: "#737373",
            surface: "#141414",
            line: "#262626",
        }
    } else {
        Pal {
            ink: "#0A0A0A",
            muted: "#5C5C5C",
            faint: "#8F8F8F",
            surface: "#F7F7F8",
            line: "#E4E4E7",
        }
    }
}

fn signed(text: &str) -> String {
    if text.starts_with('-') || text.starts_with('+') {
        group(text)
    } else {
        format!("+{}", group(text))
    }
}

/// Drop trailing zeros past the second decimal: `1665.50000000` -> `1665.50`.
fn tidy(text: &str) -> String {
    let mut s = text.to_string();
    while s.contains('.') && s.ends_with('0') && s.split_once('.').is_some_and(|(_, f)| f.len() > 2)
    {
        s.pop();
    }
    s
}

fn decimals(text: &str) -> usize {
    text.split_once('.').map_or(0, |(_, f)| f.len().min(8))
}

pub fn draw(card: &Card) -> (String, String) {
    let tidy_card = Card {
        entry: tidy(&card.entry),
        exit: tidy(&card.exit),
        size: card.size.as_deref().map(tidy),
        pnl: tidy(&card.pnl),
        symbol: card.symbol.clone(),
        market: card.market.clone(),
        quote: card.quote.clone(),
        roi: card.roi.clone(),
        path: card.path.clone(),
        handle: card.handle.clone(),
        brand: card.brand.clone(),
        ..*card
    };
    let c = &tidy_card;
    let p = pal(c.dark);
    let accent = if c.positive { brand::GREEN } else { brand::RED };
    let (w, h) = (f64::from(W), f64::from(H));
    let mut svg = Svg::new(W, H);
    backdrop(&mut svg, w, h, accent, (330.0, 250.0), c.dark);

    // Header: token badge, pair, market, side pill, handle.
    let seed: usize = c.symbol.bytes().map(usize::from).sum();
    let letter: String = c
        .symbol
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_default();
    brand::badge(
        &mut svg,
        88.0,
        90.0,
        22.0,
        &letter,
        TOKEN_COLORS[seed % TOKEN_COLORS.len()],
    );
    svg.text(122.0, 101.0, &c.symbol, Text::new(30.0, 700, p.ink));
    let mut x = 122.0 + text_width(&c.symbol, 30.0, 700, false) + 14.0;
    if let Some(m) = &c.market {
        svg.text(x, 100.0, m, Text::new(18.0, 400, p.muted));
        x += text_width(m, 18.0, 400, false) + 18.0;
    }
    let side = match c.side {
        Side::Long => "Long",
        Side::Short => "Short",
    };
    let label = match c.leverage {
        Some(l) => format!("{side}  {l}x"),
        None => side.to_string(),
    };
    let pw = text_width(&label, 15.0, 700, false) + 28.0;
    svg.rect(
        x,
        72.0,
        pw,
        32.0,
        16.0,
        Paint::both(accent, accent, 1.0).opacity(0.14),
    );
    svg.rect(
        x,
        72.0,
        pw,
        32.0,
        16.0,
        Paint::stroke(accent, 1.0).opacity(0.45),
    );
    svg.text(
        x + pw / 2.0,
        93.0,
        &label,
        Text::new(15.0, 700, accent).middle(),
    );
    if let Some(hd) = &c.handle {
        svg.text(1136.0, 100.0, hd, Text::new(18.0, 400, p.muted).end());
    }
    svg.line(64.0, 132.0, 1136.0, 132.0, p.line, 1.0);

    // Hero return.
    svg.text(
        64.0,
        174.0,
        "RETURN ON INVESTMENT",
        Text::new(13.0, 600, p.muted).spacing(1.6),
    );
    let hero = format!("{}%", signed(&c.roi));
    let fit = (500.0 / text_width(&hero, 118.0, 500, true)).min(1.0);
    let size = (118.0 * fit).floor();
    svg.text(
        60.0,
        204.0 + size * 0.76,
        &hero,
        Text::new(size, 500, accent).mono(),
    );
    svg.line(64.0, 320.0, 544.0, 320.0, p.line, 1.0);
    svg.text(
        64.0,
        352.0,
        "REALIZED PNL",
        Text::new(13.0, 600, p.muted).spacing(1.6),
    );
    let pnl = signed(&c.pnl);
    svg.text(64.0, 398.0, &pnl, Text::new(46.0, 500, p.ink).mono());
    if !c.quote.is_empty() {
        let pw = text_width(&pnl, 46.0, 500, true);
        svg.text(
            64.0 + pw + 12.0,
            398.0,
            &c.quote,
            Text::new(20.0, 600, p.muted),
        );
    }

    // Price path panel.
    let (px, py, pw, ph) = (584.0, 156.0, 552.0, 238.0);
    svg.rect(px, py, pw, ph, 16.0, Paint::both(p.surface, p.line, 1.0));
    svg.text(
        px + 22.0,
        py + 34.0,
        "PRICE PATH",
        Text::new(12.0, 600, p.muted).spacing(1.6),
    );
    svg.text(
        px + pw - 22.0,
        py + 34.0,
        &c.symbol,
        Text::new(12.0, 600, p.faint).spacing(1.2).end(),
    );
    let fallback: Vec<f64> = vec![
        c.entry.parse().unwrap_or(0.0),
        c.exit.parse().unwrap_or(0.0),
    ];
    let pts: &[f64] = if c.path.len() >= 2 {
        &c.path
    } else {
        &fallback
    };
    let (lo, hi) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    let span = if hi > lo {
        hi - lo
    } else {
        hi.abs().max(1.0) * 0.02
    };
    let (lo, hi) = (lo - span * 0.12, hi + span * 0.12);
    let (cx0, cx1) = (px + 24.0, px + pw - 104.0);
    let (cy0, cy1) = (py + 62.0, py + ph - 40.0);
    let ypos = |v: f64| cy1 - (v - lo) / (hi - lo) * (cy1 - cy0);
    let dp = decimals(&c.entry)
        .max(decimals(&c.exit))
        .min(6)
        .max(if hi >= 1.0 { 2 } else { 4 })
        .min(if hi >= 1.0 { 4 } else { 8 });
    for k in 0..4 {
        let v = lo + (hi - lo) * (3 - k) as f64 / 3.0;
        let y = ypos(v);
        svg.line_dash(cx0, y, cx1, y, p.line, 1.0, Some("4 5"));
        svg.text(
            px + pw - 22.0,
            y + 4.0,
            &fixed_grouped(v, dp),
            Text::new(12.0, 400, p.faint).mono().end(),
        );
    }
    let last = pts.len() - 1;
    let xs = |i: usize| cx0 + (cx1 - cx0) * i as f64 / last as f64;
    let mut d = String::new();
    for (i, v) in pts.iter().enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&format!(
            "{} {}",
            snapfzz_shared_render::svg::n(xs(i)),
            snapfzz_shared_render::svg::n(ypos(*v))
        ));
    }
    svg.def(&format!(
        "<linearGradient id=\"area\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{accent}\" stop-opacity=\"0.30\"/><stop offset=\"1\" stop-color=\"{accent}\" stop-opacity=\"0\"/></linearGradient>"
    ));
    let area = format!(
        "{d}L{} {}L{} {}Z",
        snapfzz_shared_render::svg::n(cx1),
        snapfzz_shared_render::svg::n(cy1),
        snapfzz_shared_render::svg::n(cx0),
        snapfzz_shared_render::svg::n(cy1)
    );
    svg.path(&area, Paint::fill("url(#area)"));
    svg.raw(&format!("<path d=\"{d}\" fill=\"none\" stroke=\"{accent}\" stroke-width=\"3\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>"));
    let (sx, sy, ex, ey) = (xs(0), ypos(pts[0]), xs(last), ypos(pts[last]));
    svg.circle(sx, sy, 6.0, Paint::both(p.surface, p.ink, 2.5));
    svg.circle(ex, ey, 9.0, Paint::fill(accent).opacity(0.25));
    svg.circle(ex, ey, 5.5, Paint::fill(accent));
    for (tx, ty, text, anchor_end) in [(sx, sy, "ENTRY", false), (ex, ey, "EXIT", true)] {
        let tw = text_width(text, 11.0, 700, false) + 18.0;
        let lx = if anchor_end {
            (tx - tw + 6.0).max(cx0)
        } else {
            tx - 6.0
        };
        let ly = if ty > cy0 + 40.0 {
            ty - 38.0
        } else {
            ty + 16.0
        };
        svg.rect(lx, ly, tw, 22.0, 6.0, Paint::both(p.surface, p.line, 1.0));
        svg.text(
            lx + tw / 2.0,
            ly + 15.0,
            text,
            Text::new(11.0, 700, p.ink).middle().spacing(1.0),
        );
    }
    if let (Some(a), Some(b)) = (c.opened_at, c.closed_at) {
        svg.text(
            cx0,
            py + ph - 14.0,
            &time::month_day_upper(a),
            Text::new(11.0, 600, p.faint).mono(),
        );
        svg.text(
            cx1,
            py + ph - 14.0,
            &time::month_day_upper(b),
            Text::new(11.0, 600, p.faint).mono().end(),
        );
    }

    // Metrics bar.
    let mut cells: Vec<(&str, String, String)> = vec![
        ("ENTRY PRICE", group(&c.entry), c.quote.clone()),
        ("EXIT PRICE", group(&c.exit), c.quote.clone()),
    ];
    if let Some(s) = &c.size {
        cells.push(("SIZE", group(s), c.quote.clone()));
    } else if let Some(l) = c.leverage {
        cells.push(("LEVERAGE", format!("{l}x"), String::new()));
    }
    let (bx, by, bw, bh) = (64.0, 424.0, 1072.0, 98.0);
    svg.rect(bx, by, bw, bh, 16.0, Paint::both(p.surface, p.line, 1.0));
    let cw = bw / cells.len() as f64;
    for (i, (label, value, unit)) in cells.iter().enumerate() {
        let x = bx + cw * i as f64 + 28.0;
        if i > 0 {
            svg.line(
                bx + cw * i as f64,
                by + 22.0,
                bx + cw * i as f64,
                by + bh - 22.0,
                p.line,
                1.0,
            );
        }
        svg.text(
            x,
            by + 36.0,
            label,
            Text::new(12.0, 600, p.muted).spacing(1.6),
        );
        svg.text(x, by + 76.0, value, Text::new(32.0, 500, p.ink).mono());
        if !unit.is_empty() {
            let vw = text_width(value, 32.0, 500, true);
            svg.text(x + vw + 8.0, by + 76.0, unit, Text::new(13.0, 600, p.faint));
        }
    }

    // Footer.
    svg.line(24.0, 536.0, w - 24.0, 536.0, p.line, 1.0);
    let when = c.closed_at.map(time::date_time_utc);
    brand::footer(
        &mut svg,
        64.0,
        1136.0,
        566.0,
        c.dark,
        c.white_label,
        c.brand.as_deref(),
    );
    if let Some(t) = when {
        if c.white_label {
            svg.text(
                1136.0,
                565.0,
                &t,
                Text::new(14.0, 400, p.faint).mono().end(),
            );
        } else {
            svg.line(188.0, 549.0, 188.0, 567.0, p.line, 1.0);
            svg.text(204.0, 565.0, &t, Text::new(14.0, 400, p.faint).mono());
        }
    }

    brand::disclaimer(&mut svg, w / 2.0, 594.0, 1072.0, 11.0, p.muted);

    let lev = c.leverage.map_or(String::new(), |l| format!(" {l}x"));
    let alt = format!(
        "{side} {}{lev}: {}% return, {pnl} {} realized PnL, entry {}, exit {}.",
        c.symbol,
        signed(&c.roi),
        c.quote,
        c.entry,
        c.exit
    );
    (
        svg.finish(),
        alt.split_whitespace().collect::<Vec<_>>().join(" "),
    )
}
