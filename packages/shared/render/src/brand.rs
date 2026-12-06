//! Snapfzz brand for images: ink, orange #FF9900, Geist (design-system).

use crate::svg::{Paint, Svg, Text};

pub const INK: &str = "#0A0A0A";
pub const INK_2: &str = "#111111";
pub const INK_3: &str = "#1C1C1C";
pub const LINE_DARK: &str = "#262626";
pub const ORANGE: &str = "#FF9900";
pub const WHITE: &str = "#FFFFFF";
pub const LINE_LIGHT: &str = "#EAEAEA";
pub const MUTED: &str = "#5C5C5C";
pub const FAINT: &str = "#8F8F8F";
pub const MUTED_DARK: &str = "#A1A1A1";
pub const GREEN: &str = "#22C55E";
pub const RED: &str = "#EF4444";
pub const BRAND_URL: &str = "snapfzz.com";

/// The lightning mark, in a 512 box (packages/design-system/brand/snapfzz-api.svg).
const BOLT: &str = "M290 110L150 270L250 270L210 430L370 230L260 230Z";

/// The orange bolt with its top-left at (x, y), `size` pixels high.
pub fn bolt(svg: &mut Svg, x: f64, y: f64, size: f64) {
    let k = size / 320.0;
    // The bolt spans x 150..370, y 110..430 in the 512 box.
    let m = format!(
        "<path d=\"{BOLT}\" fill=\"{ORANGE}\" transform=\"translate({} {}) scale({})\"/>",
        crate::svg::n(x - 150.0 * k),
        crate::svg::n(y - 110.0 * k),
        crate::svg::n(k)
    );
    svg.raw(&m);
}

/// Colours a footer needs on a dark or a light card.
#[derive(Clone, Copy)]
pub struct Footer<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub dark: bool,
}

/// Footer on one baseline: bolt and name on the left, the site on the right.
/// With `white_label` the bolt, name and site are replaced by `brand`, or left
/// out when there is none.
pub fn footer(
    svg: &mut Svg,
    left: f64,
    right: f64,
    y: f64,
    dark: bool,
    white_label: bool,
    brand: Option<&str>,
) {
    let (ink, faint) = if dark { (WHITE, FAINT) } else { (INK, FAINT) };
    if white_label {
        if let Some(b) = brand {
            svg.text(left, y, b, Text::new(15.0, 600, ink));
        }
        return;
    }
    bolt(svg, left, y - 20.0, 26.0);
    svg.text(left + 36.0, y, "snapfzz", Text::new(18.0, 700, ink));
    svg.text(right, y, BRAND_URL, Text::new(15.0, 400, faint).end());
}

/// A pill: rounded outline with text inside; returns its width.
pub fn pill(
    svg: &mut Svg,
    x: f64,
    y: f64,
    label: &str,
    text: &str,
    fill: &str,
    stroke: &str,
) -> f64 {
    let w = 24.0 + label.chars().count() as f64 * 8.6;
    svg.rect(x, y, w, 36.0, 10.0, Paint::both(fill, stroke, 1.0));
    svg.text(
        x + w / 2.0,
        y + 23.5,
        label,
        Text::new(15.0, 700, text).middle(),
    );
    w
}

/// Page and card for the dark share cards: ink page, a rounded card with a
/// hairline border, a faint grid, and a soft glow of `accent` behind the hero.
pub fn backdrop(svg: &mut Svg, w: f64, h: f64, accent: &str, glow_at: (f64, f64), dark: bool) {
    let (page, card, line, grid) = if dark {
        (INK, "#0F0F0F", LINE_DARK, "#FFFFFF")
    } else {
        ("#F4F4F5", WHITE, LINE_LIGHT, "#000000")
    };
    svg.def(&format!(
        "<radialGradient id=\"glow\" cx=\"{}\" cy=\"{}\" r=\"0.55\"><stop offset=\"0\" stop-color=\"{accent}\" stop-opacity=\"{}\"/><stop offset=\"1\" stop-color=\"{accent}\" stop-opacity=\"0\"/></radialGradient>\
         <pattern id=\"grid\" width=\"40\" height=\"40\" patternUnits=\"userSpaceOnUse\"><path d=\"M40 0H0V40\" fill=\"none\" stroke=\"{grid}\" stroke-opacity=\"0.035\" stroke-width=\"1\"/></pattern>",
        crate::svg::n(glow_at.0 / w),
        crate::svg::n(glow_at.1 / h),
        if dark { "0.22" } else { "0.14" }
    ));
    svg.rect(0.0, 0.0, w, h, 0.0, Paint::fill(page));
    svg.rect(
        24.0,
        24.0,
        w - 48.0,
        h - 48.0,
        28.0,
        Paint::both(card, line, 1.0),
    );
    svg.rect(
        24.0,
        24.0,
        w - 48.0,
        h - 48.0,
        28.0,
        Paint::fill("url(#grid)"),
    );
    svg.rect(
        24.0,
        24.0,
        w - 48.0,
        h - 48.0,
        28.0,
        Paint::fill("url(#glow)"),
    );
}

/// Colour and short letter of a chain, for badges. Unknown chains are grey.
pub fn chain_style(chain: &str) -> (&'static str, &'static str) {
    let key = chain.to_ascii_lowercase();
    let key = key.split(':').next().unwrap_or("");
    match key {
        "ethereum" | "eth" | "evm" | "mainnet" => ("#627EEA", "E"),
        "arbitrum" | "arb" => ("#28A0F0", "A"),
        "optimism" | "op" => ("#FF0420", "O"),
        "base" => ("#0052FF", "B"),
        "polygon" | "matic" => ("#8247E5", "P"),
        "bnb" | "bsc" => ("#F0B90B", "B"),
        "avalanche" | "avax" => ("#E84142", "A"),
        "solana" | "sol" => ("#9945FF", "S"),
        "bitcoin" | "btc" => ("#F7931A", "B"),
        "ton" => ("#0098EA", "T"),
        "sui" => ("#4DA2FF", "S"),
        "tron" | "trx" => ("#FF060A", "T"),
        _ => ("#737373", "?"),
    }
}

/// A filled circle with one letter in it.
pub fn badge(svg: &mut Svg, cx: f64, cy: f64, r: f64, letter: &str, color: &str) {
    svg.circle(cx, cy, r, Paint::fill(color));
    svg.text(
        cx,
        cy + r * 0.36,
        letter,
        Text::new(r * 1.05, 700, WHITE).middle(),
    );
}

/// Printed on every image and document, white label included.
pub const DISCLAIMER: &str = "For analytics, research and educational use only. Not legal, tax, accounting or investment advice, and not an official record.";

/// The lighter note on a payment request: it is a request to pay, not a tax invoice.
pub const PAYMENT_REQUEST_NOTICE: &str = "This is a payment request, not a tax invoice.";

/// The disclaimer split into lines that fit `width` at `size`.
pub fn disclaimer_lines(width: f64, size: f64) -> Vec<String> {
    notice_lines(DISCLAIMER, width, size)
}

/// `text` split into lines that fit `width` at `size`.
pub fn notice_lines(text: &str, width: f64, size: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || crate::raster::text_width(&candidate, size, 400, false) <= width {
            line = candidate;
        } else {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        }
    }
    lines.push(line);
    lines
}

/// Height the disclaimer takes at `size`: one line, or two on a narrow image.
pub fn disclaimer_height(width: f64, size: f64) -> f64 {
    disclaimer_lines(width, size).len() as f64 * (size + 3.0)
}

/// The disclaimer centered at `cx`, its last line on baseline `y`.
pub fn disclaimer(svg: &mut Svg, cx: f64, y: f64, width: f64, size: f64, color: &str) {
    notice(svg, DISCLAIMER, cx, y, width, size, color);
}

/// Any notice centered at `cx`, its last line on baseline `y`.
pub fn notice(svg: &mut Svg, text: &str, cx: f64, y: f64, width: f64, size: f64, color: &str) {
    let lines = notice_lines(text, width, size);
    let top = y - (lines.len() as f64 - 1.0) * (size + 3.0);
    for (i, l) in lines.iter().enumerate() {
        svg.text(
            cx,
            top + i as f64 * (size + 3.0),
            l,
            Text::new(size, 400, color).middle(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disclaimer_wraps_on_a_narrow_image_and_keeps_every_word() {
        let wide = disclaimer_lines(1000.0, 10.0);
        let narrow = disclaimer_lines(300.0, 10.0);
        assert_eq!(wide.len(), 1);
        assert!(narrow.len() >= 2);
        assert_eq!(narrow.join(" "), DISCLAIMER);
        assert!(disclaimer_height(300.0, 10.0) > disclaimer_height(1000.0, 10.0));
    }
}
