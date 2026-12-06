//! A small page layout for documents: A4 pages of SVG in PDF points, a cursor that moves down,
//! word wrapping with measured text, tables that repeat their header across pages, and a footer
//! with page numbers. Everything is deterministic, so a document's PDF bytes are too.

use snapfzz_shared_render::brand;
use snapfzz_shared_render::raster::text_width;
use snapfzz_shared_render::svg::{Paint, Svg, Text, n};
use std::collections::HashMap;

pub const W: f64 = 595.0;
pub const H: f64 = 842.0;
pub const MX: f64 = 48.0;
pub const TOP: f64 = 56.0;
pub const BOTTOM: f64 = H - 74.0;

pub const INK: &str = "#0A0A0A";
pub const MUTED: &str = "#5C5C5C";
pub const FAINT: &str = "#8F8F8F";
pub const LINE: &str = "#E4E4E7";

/// Text widths from the embedded fonts, cached by word.
#[derive(Default)]
pub struct Measurer {
    words: HashMap<(String, u16, bool), f64>,
}

impl Measurer {
    fn word(&mut self, w: &str, weight: u16, mono: bool) -> f64 {
        *self
            .words
            .entry((w.to_string(), weight, mono))
            .or_insert_with(|| text_width(w, 100.0, weight, mono) / 100.0)
    }

    pub fn width(&mut self, s: &str, size: f64, weight: u16, mono: bool) -> f64 {
        let space = if mono {
            self.word("0", weight, true)
        } else {
            self.word("n n", weight, false) - self.word("nn", weight, false)
        };
        let words: Vec<&str> = s.split(' ').collect();
        let sum: f64 = words.iter().map(|w| self.word(w, weight, mono)).sum();
        (sum + space * (words.len() as f64 - 1.0)) * size
    }
}

pub struct Doc {
    pub y: f64,
    pub m: Measurer,
    pages: Vec<Svg>,
    cur: Svg,
    white_label: bool,
    brand: Option<String>,
    notice: &'static str,
}

fn blank() -> Svg {
    let mut s = Svg::new(W as u32, H as u32);
    s.rect(0.0, 0.0, W, H, 0.0, Paint::fill("#FFFFFF"));
    s
}

impl Doc {
    pub fn new(white_label: bool, brand: Option<String>) -> Doc {
        Doc {
            y: TOP,
            m: Measurer::default(),
            pages: Vec::new(),
            cur: blank(),
            white_label,
            brand,
            notice: brand::DISCLAIMER,
        }
    }

    /// A different notice at the foot of every page, for a document that is not a record of anything.
    pub fn with_notice(mut self, notice: &'static str) -> Doc {
        self.notice = notice;
        self
    }

    pub fn svg(&mut self) -> &mut Svg {
        &mut self.cur
    }

    /// Start a new page when `h` more points do not fit. True when it did.
    pub fn ensure(&mut self, h: f64) -> bool {
        if self.y + h <= BOTTOM {
            return false;
        }
        let done = std::mem::replace(&mut self.cur, blank());
        self.pages.push(done);
        self.y = TOP;
        true
    }

    pub fn text(&mut self, x: f64, y: f64, s: &str, t: Text) {
        self.cur.text(x, y, s, t);
    }

    /// Lines of `s` that fit `width`, breaking at spaces, and inside a word only when it is too long alone.
    pub fn wrap(&mut self, s: &str, width: f64, size: f64, weight: u16, mono: bool) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for para in s.split('\n') {
            let mut line = String::new();
            for word in para.split(' ').filter(|w| !w.is_empty()) {
                let candidate = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if self.m.width(&candidate, size, weight, mono) <= width {
                    line = candidate;
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                let mut rest = word.to_string();
                while self.m.width(&rest, size, weight, mono) > width {
                    let mut cut = rest.chars().count().saturating_sub(1).max(1);
                    while cut > 1
                        && self.m.width(
                            &rest.chars().take(cut).collect::<String>(),
                            size,
                            weight,
                            mono,
                        ) > width
                    {
                        cut -= 1;
                    }
                    lines.push(rest.chars().take(cut).collect());
                    rest = rest.chars().skip(cut).collect();
                }
                line = rest;
            }
            lines.push(line);
        }
        lines
    }

    /// Write wrapped lines at the cursor; returns the height used.
    pub fn paragraph(&mut self, x: f64, s: &str, width: f64, t: Text, leading: f64) -> f64 {
        let lines = self.wrap(s, width, t.size, t.weight, t.mono);
        for (i, l) in lines.iter().enumerate() {
            self.cur.text(x, self.y + t.size + i as f64 * leading, l, t);
        }
        lines.len() as f64 * leading
    }

    pub fn label(&mut self, x: f64, y: f64, s: &str) {
        self.cur.text(
            x,
            y,
            &s.to_uppercase(),
            Text::new(7.5, 600, FAINT).spacing(1.2),
        );
    }

    pub fn rule(&mut self, y: f64, color: &str, width: f64) {
        self.cur.line(MX, y, W - MX, y, color, width);
    }

    /// The orange bar and a title at the top of the first page.
    pub fn title(&mut self, title: &str) {
        self.cur
            .rect(MX, 48.0, 36.0, 4.0, 2.0, Paint::fill(brand::ORANGE));
        self.cur.text(MX, 90.0, title, Text::new(28.0, 700, INK));
    }

    /// Pages with footers: brand on the left, page number on the right.
    pub fn finish(mut self) -> Vec<String> {
        self.pages.push(self.cur);
        let total = self.pages.len();
        let (wl, brand_text, notice) = (self.white_label, self.brand.clone(), self.notice);
        self.pages
            .into_iter()
            .enumerate()
            .map(|(i, mut p)| {
                p.line(MX, H - 60.0, W - MX, H - 60.0, LINE, 0.75);
                let left = if wl {
                    brand_text.clone().unwrap_or_default()
                } else {
                    "Made with Snapfzz".to_string()
                };
                if !left.is_empty() {
                    p.text(MX, H - 44.0, &left, Text::new(8.0, 400, FAINT));
                }
                let right = if wl {
                    format!("Page {} of {total}", i + 1)
                } else {
                    format!("snapfzz.com  \u{b7}  Page {} of {total}", i + 1)
                };
                p.text(W - MX, H - 44.0, &right, Text::new(8.0, 400, FAINT).end());
                brand::notice(&mut p, notice, W / 2.0, H - 27.0, W - 2.0 * MX, 7.8, MUTED);
                p.finish()
            })
            .collect()
    }
}

/// A column of a table: its left edge, whether numbers are right-aligned, and the header text.
#[derive(Clone)]
pub struct Col {
    pub x: f64,
    pub width: f64,
    pub right: bool,
    pub label: String,
}

pub struct Cell {
    pub text: String,
    pub mono: bool,
    pub weight: u16,
    pub color: &'static str,
}

impl Cell {
    pub fn new(text: impl Into<String>) -> Cell {
        Cell {
            text: text.into(),
            mono: false,
            weight: 400,
            color: INK,
        }
    }
    pub fn mono(mut self) -> Cell {
        self.mono = true;
        self.weight = 500;
        self
    }
    pub fn color(mut self, c: &'static str) -> Cell {
        self.color = c;
        self
    }
    pub fn bold(mut self) -> Cell {
        self.weight = 600;
        self
    }
}

const SIZE: f64 = 9.5;
const LEADING: f64 = 13.0;

fn header(d: &mut Doc, cols: &[Col]) {
    let y = d.y;
    for c in cols {
        let x = if c.right { c.x + c.width } else { c.x };
        let t = Text::new(7.5, 600, FAINT).spacing(1.0);
        d.svg().text(
            x,
            y + 10.0,
            &c.label.to_uppercase(),
            if c.right { t.end() } else { t },
        );
    }
    d.rule(y + 18.0, INK, 1.0);
    d.y += 18.0;
}

/// A table with a header that repeats on every page. Each row is one cell per column.
pub fn table(d: &mut Doc, cols: &[Col], rows: Vec<Vec<Cell>>) {
    d.ensure(18.0 + 30.0);
    header(d, cols);
    for row in rows {
        let wrapped: Vec<Vec<String>> = row
            .iter()
            .zip(cols)
            .map(|(cell, c)| d.wrap(&cell.text, c.width, SIZE, cell.weight, cell.mono))
            .collect();
        let lines = wrapped.iter().map(Vec::len).max().unwrap_or(1) as f64;
        let h = lines * LEADING + 12.0;
        if d.ensure(h) {
            header(d, cols);
        }
        let top = d.y;
        for ((cell, c), ls) in row.iter().zip(cols).zip(&wrapped) {
            for (i, l) in ls.iter().enumerate() {
                let t = Text::new(if cell.mono { 8.8 } else { SIZE }, cell.weight, cell.color);
                let t = if cell.mono { t.mono() } else { t };
                let (x, t) = if c.right {
                    (c.x + c.width, t.end())
                } else {
                    (c.x, t)
                };
                d.svg().text(x, top + 14.0 + i as f64 * LEADING, l, t);
            }
        }
        d.svg().line(MX, top + h, W - MX, top + h, LINE, 0.75);
        d.y += h;
    }
}

/// Label and value rows, a hairline between them. Values wrap; a row is never split across pages.
pub fn facts(d: &mut Doc, rows: Vec<(String, Cell)>) {
    let (vx, vw) = (MX + 130.0, W - MX - (MX + 130.0));
    for (label, cell) in rows {
        let lines = d.wrap(&cell.text, vw, SIZE, cell.weight, cell.mono);
        let h = lines.len() as f64 * LEADING + 12.0;
        d.ensure(h);
        let top = d.y;
        d.svg()
            .text(MX, top + 14.0, &label, Text::new(SIZE, 400, MUTED));
        for (i, l) in lines.iter().enumerate() {
            let t = Text::new(if cell.mono { 8.8 } else { SIZE }, cell.weight, cell.color);
            d.svg().text(
                vx,
                top + 14.0 + i as f64 * LEADING,
                l,
                if cell.mono { t.mono() } else { t },
            );
        }
        d.svg().line(MX, top + h, W - MX, top + h, LINE, 0.75);
        d.y += h;
    }
}

/// Quiet-zone-padded QR code drawn as one vector path, `size` points square at (x, y).
pub fn qr(svg: &mut Svg, x: f64, y: f64, size: f64, data: &str) -> bool {
    let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else {
        return false;
    };
    let w = code.width();
    let colors = code.to_colors();
    let module = size / (w as f64 + 4.0);
    let mut d = String::new();
    for row in 0..w {
        let mut col = 0;
        while col < w {
            if colors[row * w + col] == qrcode::Color::Dark {
                let start = col;
                while col < w && colors[row * w + col] == qrcode::Color::Dark {
                    col += 1;
                }
                d.push_str(&format!(
                    "M{} {}h{}v{}h-{}z",
                    n(x + (start as f64 + 2.0) * module),
                    n(y + (row as f64 + 2.0) * module),
                    n((col - start) as f64 * module),
                    n(module),
                    n((col - start) as f64 * module)
                ));
            } else {
                col += 1;
            }
        }
    }
    svg.rect(x, y, size, size, 6.0, Paint::both("#FFFFFF", LINE, 0.75));
    svg.path(&d, Paint::fill(INK));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_breaks_at_spaces_and_inside_long_words() {
        let mut d = Doc::new(false, None);
        let lines = d.wrap("alpha beta gamma delta epsilon", 80.0, 10.0, 400, false);
        assert!(
            lines.len() >= 2 && lines.iter().all(|l| d.m.width(l, 10.0, 400, false) <= 80.5),
            "{lines:?}"
        );
        assert_eq!(lines.join(" "), "alpha beta gamma delta epsilon");
        let long = d.wrap(&"x".repeat(200), 100.0, 9.0, 500, true);
        assert!(
            long.len() > 3 && long.concat() == "x".repeat(200),
            "{}",
            long.len()
        );
        assert_eq!(
            d.wrap("a\n\nb", 200.0, 10.0, 400, false),
            vec!["a", "", "b"]
        );
    }

    #[test]
    fn long_content_makes_more_pages_each_with_a_footer() {
        let mut d = Doc::new(false, None);
        for _ in 0..80 {
            d.ensure(20.0);
            d.text(MX, d.y + 10.0, "row", Text::new(10.0, 400, INK));
            d.y += 20.0;
        }
        let pages = d.finish();
        assert!(pages.len() >= 2);
        assert!(
            pages[0].contains("Page 1 of")
                && pages
                    .last()
                    .unwrap()
                    .contains(&format!("of {}", pages.len()))
        );
    }

    #[test]
    fn qr_is_a_path_and_stable() {
        let mut a = Svg::new(100, 100);
        assert!(qr(
            &mut a,
            0.0,
            0.0,
            90.0,
            "bitcoin:bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq?amount=0.0015"
        ));
        let mut b = Svg::new(100, 100);
        qr(
            &mut b,
            0.0,
            0.0,
            90.0,
            "bitcoin:bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq?amount=0.0015",
        );
        assert_eq!(a.finish(), b.finish());
    }
}
