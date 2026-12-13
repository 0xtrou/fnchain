//! The launch card: 1200 by 630, dark. Token profile on the left, a security
//! checklist and stats on the right.

use super::Card;
use fnchain_shared_render::brand::{self, backdrop};
use fnchain_shared_render::fmt::{group, short};
use fnchain_shared_render::raster::text_width;
use fnchain_shared_render::svg::{Paint, Svg, Text, n};
use fnchain_shared_render::time;

pub const W: u32 = 1200;
pub const H: u32 = 630;

const INK: &str = "#FFFFFF";
const MUTED: &str = "#A1A1A1";
const FAINT: &str = "#737373";
const SURFACE: &str = "#141414";
const LINE: &str = "#262626";
const SOLANA: &str = "#9945FF";

/// `87994262796132.813` -> `87.99T`; shorter numbers keep their digits and commas.
fn abbrev(text: &str) -> String {
    let int = text.split('.').next().unwrap_or(text);
    let d = int.len();
    let cut = |keep: usize, unit: &str| {
        let head = &int[..keep];
        let tail = &int[keep..keep + 2];
        format!("{head}.{tail}{unit}")
    };
    match d {
        13.. => cut(d - 12, "T"),
        10..=12 => cut(d - 9, "B"),
        7..=9 => cut(d - 6, "M"),
        _ => group(&fnchain_shared_render::fmt::truncate_frac(text, 2)),
    }
}

fn check(svg: &mut Svg, cx: f64, cy: f64, ok: bool) {
    let c = if ok { brand::GREEN } else { "#F59E0B" };
    svg.circle(cx, cy, 10.0, Paint::fill(c).opacity(0.16));
    svg.circle(cx, cy, 10.0, Paint::stroke(c, 1.0).opacity(0.5));
    if ok {
        svg.raw(&format!(
            "<path d=\"M{} {}l3.5 3.5l6-7\" fill=\"none\" stroke=\"{c}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
            n(cx - 5.0),
            n(cy + 0.5)
        ));
    } else {
        svg.line(cx, cy - 5.0, cx, cy + 1.0, c, 2.0);
        svg.circle(cx, cy + 5.0, 1.3, Paint::fill(c));
    }
}

pub fn draw(c: &Card) -> (String, String) {
    let (w, h) = (f64::from(W), f64::from(H));
    let mut svg = Svg::new(W, H);
    backdrop(&mut svg, w, h, brand::ACCENT, (250.0, 260.0), true);

    // Header.
    svg.rect(
        64.0,
        52.0,
        36.0,
        36.0,
        10.0,
        Paint::both("#1C1C1C", LINE, 1.0),
    );
    svg.raw(&format!(
        "<path d=\"M72 79l8-8l5 5l9-10M89 66h6v6\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
        brand::ACCENT
    ));
    svg.text(114.0, 77.0, "Launch alert", Text::new(22.0, 600, INK));
    let venue = c
        .venue
        .clone()
        .unwrap_or_else(|| "New token".to_string())
        .to_uppercase();
    let vw = text_width(&venue, 12.0, 700, false) + 48.0;
    svg.rect(
        1136.0 - vw,
        54.0,
        vw,
        32.0,
        16.0,
        Paint::both(brand::ACCENT, brand::ACCENT, 1.0).opacity(0.12),
    );
    svg.rect(
        1136.0 - vw,
        54.0,
        vw,
        32.0,
        16.0,
        Paint::stroke(brand::ACCENT, 1.0).opacity(0.4),
    );
    svg.circle(1136.0 - vw + 18.0, 70.0, 3.5, Paint::fill(brand::ACCENT));
    svg.text(
        1136.0 - vw + 30.0,
        75.0,
        &venue,
        Text::new(12.0, 700, brand::ACCENT).spacing(1.2),
    );
    svg.line(64.0, 108.0, 1136.0, 108.0, LINE, 1.0);

    // Profile card.
    let (px, py, pw, ph) = (64.0, 128.0, 440.0, 394.0);
    svg.rect(px, py, pw, ph, 20.0, Paint::both(SURFACE, LINE, 1.0));
    svg.text(
        px + 28.0,
        py + 40.0,
        "TOKEN PROFILE",
        Text::new(12.0, 600, MUTED).spacing(1.6),
    );
    let sol_w = text_width("Solana", 13.0, 600, false) + 46.0;
    svg.rect(
        px + pw - 28.0 - sol_w,
        py + 20.0,
        sol_w,
        32.0,
        16.0,
        Paint::both("#0F0F0F", LINE, 1.0),
    );
    svg.circle(
        px + pw - 28.0 - sol_w + 20.0,
        py + 36.0,
        7.0,
        Paint::fill(SOLANA),
    );
    svg.text(
        px + pw - 28.0 - sol_w + 34.0,
        py + 41.0,
        "Solana",
        Text::new(13.0, 600, INK),
    );
    svg.def(&format!(
        "<linearGradient id=\"ring\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{SOLANA}\"/></linearGradient>",
        brand::ACCENT
    ));
    let (ax, ay) = (px + 28.0 + 44.0, py + 124.0);
    svg.circle(ax, ay, 46.0, Paint::stroke("url(#ring)", 4.0));
    svg.circle(ax, ay, 38.0, Paint::fill("#1C1C1C"));
    let letter: String = c
        .symbol
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_default();
    svg.text(ax, ay + 15.0, &letter, Text::new(44.0, 700, INK).middle());
    let name_size = (60.0 * (384.0 / text_width(&c.name, 60.0, 700, false)).min(1.0)).floor();
    svg.text(
        px + 28.0,
        py + 232.0,
        &c.name,
        Text::new(name_size, 700, INK),
    );
    let tick = format!("${}", c.symbol.to_uppercase());
    let tw = text_width(&tick, 16.0, 500, true) + 28.0;
    svg.rect(
        px + 28.0,
        py + 254.0,
        tw,
        34.0,
        10.0,
        Paint::both(brand::ACCENT, brand::ACCENT, 1.0).opacity(0.12),
    );
    svg.rect(
        px + 28.0,
        py + 254.0,
        tw,
        34.0,
        10.0,
        Paint::stroke(brand::ACCENT, 1.0).opacity(0.4),
    );
    svg.text(
        px + 28.0 + tw / 2.0,
        py + 277.0,
        &tick,
        Text::new(16.0, 500, brand::ACCENT).mono().middle(),
    );
    if let Some(d) = &c.description {
        svg.text(px + 28.0, py + 322.0, d, Text::new(16.0, 400, MUTED));
    }
    svg.line(px + 28.0, py + 340.0, px + pw - 28.0, py + 340.0, LINE, 1.0);
    svg.text(
        px + 28.0,
        py + 372.0,
        "MINT",
        Text::new(12.0, 600, MUTED).spacing(1.6),
    );
    let addr = short(&c.mint, 4, 4);
    let aw = text_width(&addr, 15.0, 500, true) + 62.0;
    svg.rect(
        px + pw - 28.0 - aw,
        py + 352.0,
        aw,
        34.0,
        10.0,
        Paint::both("#0F0F0F", LINE, 1.0),
    );
    svg.text(
        px + pw - 28.0 - aw + 16.0,
        py + 374.0,
        &addr,
        Text::new(15.0, 500, INK).mono(),
    );
    let ix = px + pw - 28.0 - 28.0;
    svg.rect(ix, py + 363.0, 11.0, 11.0, 2.0, Paint::stroke(FAINT, 1.4));
    svg.rect(
        ix + 4.0,
        py + 367.0,
        11.0,
        11.0,
        2.0,
        Paint::both("#0F0F0F", FAINT, 1.4),
    );

    // Security checklist.
    let (sx, sy, sw) = (528.0, 128.0, 608.0);
    let mut rows: Vec<(&str, String, bool)> = vec![
        (
            "Mint authority",
            if c.mint_revoked {
                "Revoked".into()
            } else {
                "Active".into()
            },
            c.mint_revoked,
        ),
        (
            "Freeze authority",
            if c.freeze_revoked {
                "Revoked".into()
            } else {
                "Active".into()
            },
            c.freeze_revoked,
        ),
    ];
    if let Some(l) = &c.lp_burned {
        rows.push((
            "Liquidity burned",
            format!("{}%", group(l)),
            l.parse::<f64>().is_ok_and(|v| v >= 99.0),
        ));
    }
    if let Some(t) = &c.top10 {
        rows.push((
            "Top 10 holders",
            format!("{}%", group(t)),
            t.parse::<f64>().is_ok_and(|v| v <= 30.0),
        ));
    }
    let sh = 66.0 + rows.len() as f64 * 38.0 + 8.0;
    svg.rect(sx, sy, sw, sh, 20.0, Paint::both(SURFACE, LINE, 1.0));
    svg.text(
        sx + 28.0,
        sy + 40.0,
        "Security checklist",
        Text::new(18.0, 600, INK),
    );
    svg.text(
        sx + sw - 28.0,
        sy + 40.0,
        "ON-CHAIN CHECKS",
        Text::new(11.0, 600, FAINT).spacing(1.4).end(),
    );
    for (i, (label, value, ok)) in rows.iter().enumerate() {
        let y = sy + 70.0 + i as f64 * 38.0;
        if i > 0 {
            svg.line(sx + 28.0, y - 8.0, sx + sw - 28.0, y - 8.0, LINE, 1.0);
        }
        check(&mut svg, sx + 38.0, y + 12.0, *ok);
        svg.text(sx + 62.0, y + 18.0, label, Text::new(15.0, 500, INK));
        svg.text(
            sx + sw - 28.0,
            y + 18.0,
            value,
            Text::new(15.0, 600, if *ok { brand::GREEN } else { "#F59E0B" }).end(),
        );
    }

    // Stats grid.
    let mut stats: Vec<(&str, String, Option<String>)> = vec![("SUPPLY", abbrev(&c.supply), None)];
    if let Some((amount, asset)) = &c.liquidity {
        stats.push(("LIQUIDITY", abbrev(amount), Some(asset.clone())));
    }
    if let Some(f) = &c.fdv {
        stats.push(("FDV", format!("${}", abbrev(f)), None));
    }
    if let Some(t) = c.launched_at {
        stats.push(("LAUNCHED", time::hour_minute(t), Some("UTC".into())));
    }
    if stats.len() < 4
        && let Some(d) = c.decimals
    {
        stats.push(("DECIMALS", d.to_string(), None));
    }
    if stats.len() < 4 {
        stats.push(("STANDARD", "SPL Token".into(), None));
    }
    stats.truncate(4);
    let gy = sy + sh + 20.0;
    let cell_h = ((522.0 - gy) - 14.0) / 2.0;
    let cell_w = (sw - 14.0) / 2.0;
    for (i, (label, value, unit)) in stats.iter().enumerate() {
        let x = sx + (i % 2) as f64 * (cell_w + 14.0);
        let y = gy + (i / 2) as f64 * (cell_h + 14.0);
        svg.rect(x, y, cell_w, cell_h, 16.0, Paint::both(SURFACE, LINE, 1.0));
        svg.text(
            x + 24.0,
            y + 30.0,
            label,
            Text::new(11.0, 600, MUTED).spacing(1.6),
        );
        let vs = (30.0 * ((cell_w - 90.0) / text_width(value, 30.0, 500, true)).min(1.0)).floor();
        svg.text(
            x + 24.0,
            y + cell_h - 22.0,
            value,
            Text::new(vs, 500, INK).mono(),
        );
        if let Some(u) = unit {
            let vw = text_width(value, vs, 500, true);
            svg.text(
                x + 24.0 + vw + 8.0,
                y + cell_h - 22.0,
                u,
                Text::new(13.0, 600, FAINT),
            );
        }
    }

    // Footer.
    svg.line(24.0, 536.0, w - 24.0, 536.0, LINE, 1.0);
    brand::footer(
        &mut svg,
        64.0,
        1136.0,
        566.0,
        true,
        c.white_label,
        c.brand.as_deref(),
    );
    if let Some(t) = c.launched_at {
        let s = time::date_time_utc(t);
        if c.white_label {
            svg.text(1136.0, 565.0, &s, Text::new(14.0, 400, FAINT).mono().end());
        } else {
            svg.line(188.0, 549.0, 188.0, 567.0, LINE, 1.0);
            svg.text(204.0, 565.0, &s, Text::new(14.0, 400, FAINT).mono());
        }
    }

    brand::disclaimer(&mut svg, w / 2.0, 594.0, 1072.0, 11.0, MUTED);

    let alt = format!(
        "Launch card for {} (${}) on Solana: supply {}, mint authority {}, freeze authority {}, mint {}.",
        c.name,
        c.symbol.to_uppercase(),
        abbrev(&c.supply),
        if c.mint_revoked { "revoked" } else { "active" },
        if c.freeze_revoked {
            "revoked"
        } else {
            "active"
        },
        short(&c.mint, 4, 4)
    );
    (svg.finish(), alt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abbreviations() {
        assert_eq!(abbrev("87994262796132.813"), "87.99T");
        assert_eq!(abbrev("1000000000"), "1.00B");
        assert_eq!(abbrev("1500000"), "1.50M");
        assert_eq!(abbrev("85.0"), "85.0");
        assert_eq!(abbrev("999999"), "999,999");
    }
}
