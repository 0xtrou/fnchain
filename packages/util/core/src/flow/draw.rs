//! The flow diagram: header with chips, one column of address cards per hop, Sankey
//! bands between them, and a legend. Dark like a graph explorer, or light.

use super::graph::Graph;
use snapfzz_shared_render::brand;
use snapfzz_shared_render::fmt::{fixed, fixed_grouped, group, short};
use snapfzz_shared_render::raster::text_width;
use snapfzz_shared_render::svg::{Paint, Svg, Text, n};

pub struct Cfg {
    pub title: String,
    pub dark: bool,
    pub width: Option<u32>,
    pub white_label: bool,
    pub brand: Option<String>,
}

struct Pal {
    page: &'static str,
    card: &'static str,
    line: &'static str,
    ink: &'static str,
    muted: &'static str,
    faint: &'static str,
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            page: "#0B0D10",
            card: "#12151A",
            line: "#252A32",
            ink: "#F4F4F5",
            muted: "#A1A1AA",
            faint: "#71717A",
        }
    } else {
        Pal {
            page: "#FFFFFF",
            card: "#FFFFFF",
            line: "#E4E4E7",
            ink: "#0A0A0A",
            muted: "#52525B",
            faint: "#8F8F8F",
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

struct Band {
    edge: usize,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
    t1: f64,
    t2: f64,
}

pub fn draw(g: &Graph, cfg: &Cfg) -> (String, u32, u32, String) {
    let p = pal(cfg.dark);
    let ncols = g.columns.len();
    let (m, card_h, vgap) = (64.0, 88.0, 26.0);
    let head = 178.0;
    let min_w = (2.0 * m + ncols as f64 * 236.0 + (ncols as f64 - 1.0) * 210.0).max(1400.0);
    let w = cfg.width.map_or(min_w, f64::from);
    let card_w = ((w - 2.0 * m - (ncols as f64 - 1.0) * 190.0) / ncols as f64).clamp(170.0, 236.0);
    let gap = if ncols > 1 {
        (w - 2.0 * m - ncols as f64 * card_w) / (ncols as f64 - 1.0)
    } else {
        0.0
    };
    let max_col = g.columns.iter().map(Vec::len).max().unwrap_or(1) as f64;
    let disc_h = brand::disclaimer_height(w - 2.0 * m, 11.0);
    let foot = 96.0 + disc_h;
    let h = (head + max_col * card_h + (max_col - 1.0) * vgap + foot + 36.0).max(620.0);
    let (wi, hi) = (w as u32, h as u32);
    let mut svg = Svg::new(wi, hi);
    svg.def(&format!(
        "<radialGradient id=\"top\" cx=\"0.1\" cy=\"0\" r=\"0.6\"><stop offset=\"0\" stop-color=\"{}\" stop-opacity=\"{}\"/><stop offset=\"1\" stop-color=\"{}\" stop-opacity=\"0\"/></radialGradient>",
        brand::ORANGE,
        if cfg.dark { "0.10" } else { "0.07" },
        brand::ORANGE
    ));
    svg.rect(0.0, 0.0, w, h, 0.0, Paint::fill(p.page));
    svg.rect(0.0, 0.0, w, h, 0.0, Paint::fill("url(#top)"));

    // Card geometry.
    let plot_h = h - head - foot;
    let mut cx = vec![0.0; g.nodes.len()];
    let mut cy = vec![0.0; g.nodes.len()];
    for (c, col) in g.columns.iter().enumerate() {
        let total = col.len() as f64 * card_h + (col.len() as f64 - 1.0) * vgap;
        let y0 = head + (plot_h - total) / 2.0;
        for (i, v) in col.iter().enumerate() {
            cx[*v] = m + c as f64 * (card_w + gap);
            cy[*v] = y0 + i as f64 * (card_h + vgap) + card_h / 2.0;
        }
    }

    // Band ports: bands leave and enter a card stacked around its middle.
    let node_value = |v: usize| {
        let (i, o): (f64, f64) = g.edges.iter().fold((0.0, 0.0), |(i, o), e| {
            (
                i + if e.to == v { e.value } else { 0.0 },
                o + if e.from == v { e.value } else { 0.0 },
            )
        });
        i.max(o)
    };
    let gmax = (0..g.nodes.len())
        .map(node_value)
        .fold(f64::MIN_POSITIVE, f64::max);
    let thick = |v: f64| (v / gmax * (card_h - 24.0)).max(2.0);
    let mut out_top = vec![0.0; g.edges.len()];
    let mut in_top = vec![0.0; g.edges.len()];
    for v in 0..g.nodes.len() {
        let mut outs: Vec<usize> = (0..g.edges.len())
            .filter(|e| g.edges[*e].from == v)
            .collect();
        outs.sort_by(|a, b| cy[g.edges[*a].to].total_cmp(&cy[g.edges[*b].to]));
        let total: f64 = outs.iter().map(|e| thick(g.edges[*e].value)).sum();
        let mut y = cy[v] - total / 2.0;
        for e in outs {
            out_top[e] = y;
            y += thick(g.edges[e].value);
        }
        let mut ins: Vec<usize> = (0..g.edges.len()).filter(|e| g.edges[*e].to == v).collect();
        ins.sort_by(|a, b| cy[g.edges[*a].from].total_cmp(&cy[g.edges[*b].from]));
        let total: f64 = ins.iter().map(|e| thick(g.edges[*e].value)).sum();
        let mut y = cy[v] - total / 2.0;
        for e in ins {
            in_top[e] = y;
            y += thick(g.edges[e].value);
        }
    }
    let bands: Vec<Band> = (0..g.edges.len())
        .map(|e| {
            let t = thick(g.edges[e].value);
            Band {
                edge: e,
                x1: cx[g.edges[e].from] + card_w,
                x2: cx[g.edges[e].to],
                y1: out_top[e],
                y2: in_top[e],
                t1: t,
                t2: t,
            }
        })
        .collect();

    // Header.
    svg.text(m, 78.0, &cfg.title, Text::new(34.0, 700, p.ink));
    let transfers = g.edges.len() + g.skipped;
    svg.text(
        m,
        108.0,
        &format!("{transfers} transfers between {} addresses", g.nodes.len()),
        Text::new(15.0, 400, p.muted),
    );
    let mut chains: Vec<&str> = g.nodes.iter().filter_map(|n| n.chain.as_deref()).collect();
    chains.sort_unstable();
    chains.dedup();
    let mut chips: Vec<String> = Vec::new();
    let total = g.total();
    if g.usd_mode {
        chips.push(format!("Total {}", usd_text(total)));
    } else if let Some(a) = g.edges.first() {
        chips.push(format!("Total {} {}", plain(total), a.asset));
    }
    chips.push(format!(
        "{} hop{}",
        ncols - 1,
        if ncols == 2 { "" } else { "s" }
    ));
    if !chains.is_empty() {
        chips.push(format!(
            "{} chain{}",
            chains.len(),
            if chains.len() == 1 { "" } else { "s" }
        ));
    }
    let mut x = w - m;
    for (i, c) in chips.iter().enumerate().rev() {
        let cw = text_width(c, 14.0, 600, false) + 32.0;
        x -= cw;
        let first = i == 0;
        svg.rect(
            x,
            52.0,
            cw,
            36.0,
            10.0,
            Paint::both(
                if first { "#FF9900" } else { p.card },
                if first { "#FF9900" } else { p.line },
                1.0,
            ),
        );
        svg.text(
            x + cw / 2.0,
            75.0,
            c,
            Text::new(14.0, 600, if first { "#0A0A0A" } else { p.ink }).middle(),
        );
        x -= 10.0;
    }

    // Column captions.
    for c in 0..ncols {
        let label = if c == 0 {
            "SOURCES".to_string()
        } else if c == ncols - 1 {
            "DESTINATIONS".to_string()
        } else {
            format!("HOP {c}")
        };
        let x = m + c as f64 * (card_w + gap);
        svg.text(
            x,
            head - 30.0,
            &label,
            Text::new(11.0, 600, p.faint).spacing(1.6),
        );
        svg.line(x, head - 18.0, x + card_w, head - 18.0, p.line, 1.0);
    }

    // Bands.
    let color_of = |v: usize| {
        g.nodes[v]
            .chain
            .as_deref()
            .map_or("#8A8F98", |c| brand::chain_style(c).0)
    };
    for b in &bands {
        let e = &g.edges[b.edge];
        svg.def(&format!(
            "<linearGradient id=\"e{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"0\" x2=\"{}\" y2=\"0\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient>",
            b.edge,
            n(b.x1),
            n(b.x2),
            color_of(e.from),
            color_of(e.to)
        ));
        let xm = (b.x1 + b.x2) / 2.0;
        let d = format!(
            "M{} {}C{} {} {} {} {} {}L{} {}C{} {} {} {} {} {}Z",
            n(b.x1),
            n(b.y1),
            n(xm),
            n(b.y1),
            n(xm),
            n(b.y2),
            n(b.x2),
            n(b.y2),
            n(b.x2),
            n(b.y2 + b.t2),
            n(xm),
            n(b.y2 + b.t2),
            n(xm),
            n(b.y1 + b.t1),
            n(b.x1),
            n(b.y1 + b.t1)
        );
        svg.raw(&format!(
            "<path d=\"{d}\" fill=\"url(#e{})\" fill-opacity=\"{}\" stroke=\"{}\" stroke-opacity=\"0.14\" stroke-width=\"1\"/>",
            b.edge,
            if cfg.dark { "0.55" } else { "0.5" },
            p.ink
        ));
    }

    // Cards.
    for (v, node) in g.nodes.iter().enumerate() {
        let (x, y) = (cx[v], cy[v] - card_h / 2.0);
        svg.rect(x, y, card_w, card_h, 14.0, Paint::both(p.card, p.line, 1.0));
        let (color, letter) = node
            .chain
            .as_deref()
            .map_or(("#737373", "?"), brand::chain_style);
        brand::badge(&mut svg, x + 28.0, y + 30.0, 13.0, letter, color);
        if let Some(name) = &node.name {
            svg.text(x + 52.0, y + 28.0, name, Text::new(14.0, 600, p.ink));
            svg.text(
                x + 52.0,
                y + 46.0,
                &short(&node.address, 6, 4),
                Text::new(11.5, 500, p.muted).mono(),
            );
        } else {
            svg.text(
                x + 52.0,
                y + 35.0,
                &short(&node.address, 6, 4),
                Text::new(13.0, 500, p.ink).mono(),
            );
        }
        if node.bridge {
            svg.rect(
                x + card_w - 76.0,
                y + 12.0,
                62.0,
                20.0,
                6.0,
                Paint::both(brand::ORANGE, brand::ORANGE, 1.0).opacity(0.16),
            );
            svg.text(
                x + card_w - 45.0,
                y + 26.0,
                "Bridge",
                Text::new(10.5, 700, brand::ORANGE).middle(),
            );
        }
        svg.line(x + 14.0, y + 56.0, x + card_w - 14.0, y + 56.0, p.line, 1.0);
        let amount = if node.assets.len() == 1 {
            node.assets
                .iter()
                .next()
                .map(|(a, (i, o))| format!("{} {a}", amount_text((*i).max(*o))))
                .unwrap_or_default()
        } else {
            format!("{} assets", node.assets.len())
        };
        svg.text(
            x + 14.0,
            y + 77.0,
            &amount,
            Text::new(12.5, 500, p.ink).mono(),
        );
        if g.usd_mode {
            svg.text(
                x + card_w - 14.0,
                y + 77.0,
                &usd_text(node.usd_in.max(node.usd_out)),
                Text::new(12.5, 500, p.muted).mono().end(),
            );
        }
    }

    // Band labels: the largest bands only.
    let mut by_value: Vec<usize> = (0..g.edges.len()).collect();
    by_value.sort_by(|a, b| g.edges[*b].value.total_cmp(&g.edges[*a].value));
    for &e in by_value.iter().take(24) {
        let (edge, b) = (&g.edges[e], &bands[e]);
        let text = match (g.usd_mode, edge.usd) {
            (true, Some(u)) => format!(
                "{} {} \u{b7} {}",
                amount_text(edge.amount),
                edge.asset,
                usd_text(u)
            ),
            _ => format!("{} {}", amount_text(edge.amount), edge.asset),
        };
        let adjacent = g.nodes[edge.to].layer == g.nodes[edge.from].layer + 1;
        let lx = if adjacent {
            (b.x1 + b.x2) / 2.0
        } else {
            b.x1 + gap * 0.5
        };
        let ly = if adjacent {
            (b.y1 + b.y2 + b.t1) / 2.0
        } else {
            b.y1 + b.t1 / 2.0
        };
        let tw = text_width(&text, 11.0, 500, true) + 18.0;
        svg.rect(
            lx - tw / 2.0,
            ly - 11.0,
            tw,
            22.0,
            7.0,
            Paint::both(p.page, p.line, 1.0),
        );
        svg.text(
            lx,
            ly + 4.0,
            &text,
            Text::new(11.0, 500, p.ink).mono().middle(),
        );
    }

    // Legend and footer.
    let ly = h - foot + 22.0;
    let mut lx = m;
    for c in chains.iter().take(6) {
        let (color, _) = brand::chain_style(c);
        svg.circle(lx + 5.0, ly - 4.0, 5.0, Paint::fill(color));
        let name = c
            .chars()
            .next()
            .map(|f| f.to_uppercase().collect::<String>() + &c[f.len_utf8()..])
            .unwrap_or_default();
        svg.text(lx + 16.0, ly, &name, Text::new(13.0, 400, p.muted));
        lx += 16.0 + text_width(&name, 13.0, 400, false) + 22.0;
    }
    svg.text(
        w - m,
        ly,
        if g.usd_mode {
            "Band width follows USD value"
        } else {
            "Band width follows amount"
        },
        Text::new(13.0, 400, p.faint).end(),
    );
    svg.line(m, h - foot + 40.0, w - m, h - foot + 40.0, p.line, 1.0);
    brand::footer(
        &mut svg,
        m,
        w - m,
        h - 24.0 - disc_h,
        cfg.dark,
        cfg.white_label,
        cfg.brand.as_deref(),
    );

    brand::disclaimer(&mut svg, w / 2.0, h - 12.0, w - 2.0 * m, 11.0, p.muted);

    let alt = format!(
        "{}: {transfers} transfers between {} addresses over {} hop{}{}.",
        cfg.title,
        g.nodes.len(),
        ncols - 1,
        if ncols == 2 { "" } else { "s" },
        if g.usd_mode {
            format!(", {} in total", usd_text(total))
        } else {
            String::new()
        }
    );
    (svg.finish(), wi, hi, alt)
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
