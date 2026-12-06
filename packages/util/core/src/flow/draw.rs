//! The flow diagram, kept plain: thin bars for addresses, soft bands for the flows between them, a
//! two-line label next to each bar, one line of summary on top. Dark, or light.

use super::graph::Graph;
use snapfzz_shared_render::brand;
use snapfzz_shared_render::fmt::{fixed, fixed_grouped, group, short};
use snapfzz_shared_render::raster::text_width;
use snapfzz_shared_render::svg::{Paint, Svg, Text, esc, n};

pub struct Cfg {
    pub title: String,
    pub dark: bool,
    pub width: Option<u32>,
    pub white_label: bool,
    pub brand: Option<String>,
}

struct Pal {
    page: &'static str,
    line: &'static str,
    card: &'static str,
    ink: &'static str,
    muted: &'static str,
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            page: "#0B0D10",
            card: "#13161B",
            line: "#2A2F38",
            ink: "#F4F4F5",
            muted: "#A1A1AA",
        }
    } else {
        Pal {
            page: "#FFFFFF",
            card: "#F6F6F7",
            line: "#DDDDE1",
            ink: "#0A0A0A",
            muted: "#52525B",
        }
    }
}

/// `1250.5` from a value scaled by 10^18: two decimals when there is a whole part, six otherwise.
pub fn amount_text(v: i128) -> String {
    let (whole, frac) = (v / 1_000_000_000_000_000_000, v % 1_000_000_000_000_000_000);
    let digits = format!("{frac:018}");
    let mut f = digits[..if whole > 0 { 2 } else { 6 }].to_string();
    while f.ends_with('0') {
        f.pop();
    }
    let w = group(&whole.to_string());
    if f.is_empty() { w } else { format!("{w}.{f}") }
}

pub fn usd_text(v: f64) -> String {
    if v >= 1e9 {
        format!("${}B", fixed(v / 1e9, 2))
    } else if v >= 1e6 {
        format!("${}M", fixed(v / 1e6, 2))
    } else if v >= 1e3 {
        format!("${}K", fixed(v / 1e3, 2))
    } else {
        format!("${}", fixed(v, 2))
    }
}

fn plain(v: f64) -> String {
    let mut s = fixed_grouped(v, 2);
    while s.ends_with('0') && s.contains('.') {
        s.pop();
    }
    s.trim_end_matches('.').to_string()
}

const CARD_W: f64 = 214.0;
const CARD_H: f64 = 104.0;

struct Placed {
    x: f64,
    y: f64,
}

fn cap(s: &str) -> String {
    let mut cs = s.chars();
    cs.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + cs.as_str()
    })
}

/// A small tile in the header: a big number over a muted caption.
fn stat(svg: &mut Svg, x: f64, value: &str, caption: &str, p: &Pal) {
    svg.rect(x, 40.0, 150.0, 64.0, 12.0, Paint::fill(p.card));
    svg.rect(x + 0.5, 40.5, 149.0, 63.0, 12.0, Paint::stroke(p.line, 1.0));
    svg.text(x + 20.0, 78.0, value, Text::new(26.0, 700, p.ink));
    svg.text(
        x + 20.0 + text_width(value, 26.0, 700, false) + 10.0,
        78.0,
        caption,
        Text::new(13.0, 500, p.muted),
    );
}

pub fn draw(g: &Graph, cfg: &Cfg) -> (String, u32, u32, String) {
    let p = pal(cfg.dark);
    let ncols = g.columns.len();
    let m = 56.0;
    let min_w = 2.0 * m + ncols as f64 * CARD_W + (ncols as f64 - 1.0) * 90.0;
    let w = cfg.width.map_or(min_w.max(1200.0), f64::from);
    let span = if ncols > 1 {
        (w - 2.0 * m - CARD_W) / (ncols as f64 - 1.0)
    } else {
        0.0
    };
    let max_col = g.columns.iter().map(Vec::len).max().unwrap_or(1) as f64;
    let head = 150.0;
    let row = CARD_H + 30.0;
    let plot_h = (max_col * row - 30.0).max(CARD_H * 2.0 + 30.0);
    let disc_h = brand::disclaimer_height(w - 2.0 * m, 11.0);
    let foot = 92.0 + disc_h;
    let h = head + plot_h + foot;
    let (img_w, img_h) = (w as u32, h as u32);
    let mut svg = Svg::new(img_w, img_h);
    svg.rect(0.0, 0.0, w, h, 0.0, Paint::fill(p.page));

    let mut at: Vec<Placed> = g.nodes.iter().map(|_| Placed { x: 0.0, y: 0.0 }).collect();
    for (c, col) in g.columns.iter().enumerate() {
        let total = col.len() as f64 * CARD_H + (col.len() as f64 - 1.0) * 30.0;
        let mut y = head + (plot_h - total) / 2.0;
        for v in col {
            at[*v] = Placed {
                x: m + c as f64 * span,
                y,
            };
            y += CARD_H + 30.0;
        }
    }

    // Band thickness follows the value, between a hairline and most of a card.
    let top = g
        .edges
        .iter()
        .map(|e| e.value)
        .fold(f64::MIN_POSITIVE, f64::max);
    let thick: Vec<f64> = g
        .edges
        .iter()
        .map(|e| (e.value / top * 64.0).clamp(8.0, 64.0))
        .collect();
    let mut out_y = vec![0.0; g.edges.len()];
    let mut in_y = vec![0.0; g.edges.len()];
    let centre = |v: usize| at[v].y + CARD_H / 2.0;
    for (v, pl) in at.iter().enumerate() {
        let mut outs: Vec<usize> = (0..g.edges.len())
            .filter(|e| g.edges[*e].from == v)
            .collect();
        outs.sort_by(|a, b| centre(g.edges[*a].to).total_cmp(&centre(g.edges[*b].to)));
        let sum: f64 =
            outs.iter().map(|e| thick[*e]).sum::<f64>() + 4.0 * outs.len().saturating_sub(1) as f64;
        let mut y = pl.y + (CARD_H - sum.min(CARD_H - 8.0)) / 2.0;
        for e in outs {
            out_y[e] = y;
            y += thick[e] + 4.0;
        }
        let mut ins: Vec<usize> = (0..g.edges.len()).filter(|e| g.edges[*e].to == v).collect();
        ins.sort_by(|a, b| centre(g.edges[*a].from).total_cmp(&centre(g.edges[*b].from)));
        let sum: f64 =
            ins.iter().map(|e| thick[*e]).sum::<f64>() + 4.0 * ins.len().saturating_sub(1) as f64;
        let mut y = pl.y + (CARD_H - sum.min(CARD_H - 8.0)) / 2.0;
        for e in ins {
            in_y[e] = y;
            y += thick[e] + 4.0;
        }
    }

    // Header: title, one line of facts, three tiles.
    svg.rect(m, 44.0, 5.0, 58.0, 2.5, Paint::fill(brand::ORANGE));
    svg.text(m + 22.0, 70.0, &cfg.title, Text::new(30.0, 700, p.ink));
    let transfers = g.edges.len() + g.skipped;
    let total = g.total();
    let mut chains: Vec<&str> = g.nodes.iter().filter_map(|n| n.chain.as_deref()).collect();
    chains.sort_unstable();
    chains.dedup();
    let traced = if g.usd_mode {
        format!("{} traced", usd_text(total))
    } else {
        g.edges.first().map_or(String::new(), |a| {
            format!("{} {} traced", plain(total), a.asset)
        })
    };
    let hops = ncols - 1;
    let facts = format!(
        "{traced}  \u{b7}  {transfers} transfer{}  \u{b7}  {hops} hop{}  \u{b7}  {} chain{}",
        if transfers == 1 { "" } else { "s" },
        if hops == 1 { "" } else { "s" },
        chains.len().max(1),
        if chains.len() > 1 { "s" } else { "" }
    );
    svg.text(m + 22.0, 98.0, &facts, Text::new(14.0, 400, p.muted));
    if w >= 1100.0 {
        let tiles = [
            (transfers.to_string(), "Transfers"),
            (hops.to_string(), "Hops"),
            (chains.len().max(1).to_string(), "Chains"),
        ];
        for (i, (v, c)) in tiles.iter().enumerate() {
            stat(
                &mut svg,
                w - m - 150.0 - (2 - i) as f64 * 166.0 + 0.0 - 0.0,
                v,
                c,
                &p,
            );
        }
    }

    // Bands first, so the cards sit on top.
    let color_of = |v: usize| {
        g.nodes[v]
            .chain
            .as_deref()
            .map_or("#8A8F98", |c| brand::chain_style(c).0)
    };
    for (i, e) in g.edges.iter().enumerate() {
        let (x1, x2) = (at[e.from].x + CARD_W - 2.0, at[e.to].x + 2.0);
        let t = thick[i];
        svg.def(&format!(
            "<linearGradient id=\"e{i}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"0\" x2=\"{}\" y2=\"0\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient>",
            n(x1),
            n(x2),
            color_of(e.from),
            color_of(e.to)
        ));
        let xm = (x1 + x2) / 2.0;
        let (ya, yb) = (out_y[i], in_y[i]);
        svg.raw(&format!(
            "<path d=\"M{} {}C{} {} {} {} {} {}L{} {}C{} {} {} {} {} {}Z\" fill=\"url(#e{i})\" fill-opacity=\"{}\"/>",
            n(x1), n(ya), n(xm), n(ya), n(xm), n(yb), n(x2), n(yb),
            n(x2), n(yb + t), n(xm), n(yb + t), n(xm), n(ya + t), n(x1), n(ya + t),
            if cfg.dark { "0.55" } else { "0.45" }
        ));
    }

    // Cards: accent edge, chain badge, name, chain, amount.
    for (v, node) in g.nodes.iter().enumerate() {
        let (color, letter) = node
            .chain
            .as_deref()
            .map_or(("#8A8F98", "?"), brand::chain_style);
        let pl = &at[v];
        svg.rect(pl.x, pl.y, CARD_W, CARD_H, 12.0, Paint::fill(p.card));
        svg.rect(
            pl.x + 0.5,
            pl.y + 0.5,
            CARD_W - 1.0,
            CARD_H - 1.0,
            12.0,
            Paint::stroke(p.line, 1.0),
        );
        svg.rect(
            pl.x,
            pl.y + 10.0,
            4.0,
            CARD_H - 20.0,
            2.0,
            Paint::fill(color),
        );
        brand::badge(&mut svg, pl.x + 34.0, pl.y + 32.0, 14.0, letter, color);
        let title = node
            .name
            .clone()
            .unwrap_or_else(|| short(&node.address, 6, 4));
        let t = if node.name.is_some() {
            Text::new(15.0, 600, p.ink)
        } else {
            Text::new(14.0, 600, p.ink).mono()
        };
        svg.text(pl.x + 60.0, pl.y + 31.0, &title, t);
        if let Some(c) = node.chain.as_deref() {
            svg.text(
                pl.x + 60.0,
                pl.y + 48.0,
                &cap(c),
                Text::new(12.0, 600, color),
            );
        }
        let amount = if g.usd_mode {
            usd_text(node.usd_in.max(node.usd_out))
        } else if node.assets.len() == 1 {
            node.assets
                .iter()
                .next()
                .map(|(a, (i, o))| format!("{} {a}", amount_text((*i).max(*o))))
                .unwrap_or_default()
        } else {
            format!("{} assets", node.assets.len())
        };
        svg.text(
            pl.x + 20.0,
            pl.y + 86.0,
            &amount,
            Text::new(24.0, 700, p.ink),
        );
    }

    // Footer.
    let fy = h - 24.0 - disc_h;
    svg.line(m, fy - 36.0, w - m, fy - 36.0, p.line, 1.0);
    brand::footer(
        &mut svg,
        m,
        w - m,
        fy,
        cfg.dark,
        cfg.white_label,
        cfg.brand.as_deref(),
    );
    brand::disclaimer(&mut svg, w / 2.0, h - 12.0, w - 2.0 * m, 11.0, p.muted);

    let alt = format!(
        "{}: {transfers} transfers between {} addresses over {hops} hop{}{}.",
        cfg.title,
        g.nodes.len(),
        if hops == 1 { "" } else { "s" },
        if g.usd_mode {
            format!(", {} in total", usd_text(total))
        } else {
            String::new()
        }
    );
    let _ = (group, fixed, esc);
    (svg.finish(), img_w, img_h, alt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_and_usd() {
        assert_eq!(amount_text(1_250_500_000_000_000_000_000), "1,250.5");
        assert_eq!(amount_text(500_000_000_000_000), "0.0005");
        assert_eq!(amount_text(2_000_000_000_000_000_000), "2");
        assert_eq!(usd_text(4_100_000.0), "$4.10M");
        assert_eq!(usd_text(12.5), "$12.50");
    }
}
