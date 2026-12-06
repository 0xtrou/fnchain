//! A small SVG writer. Numbers are rounded to two decimals and printed without
//! a trailing zero, text is escaped, and every shape is one line, so the output
//! is stable text that golden vectors can compare.

use std::fmt::Write;

/// A number as SVG text: at most two decimals, no `-0`.
pub fn n(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let mut s = format!("{r:.2}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" { "0".into() } else { s }
}

/// Escape text for an element body or an attribute value.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// How a piece of text looks.
#[derive(Clone, Copy)]
pub struct Text<'a> {
    pub size: f64,
    pub weight: u16,
    pub fill: &'a str,
    pub anchor: Anchor,
    pub mono: bool,
    pub spacing: f64,
    pub opacity: f64,
}

impl<'a> Text<'a> {
    pub fn new(size: f64, weight: u16, fill: &'a str) -> Self {
        Text {
            size,
            weight,
            fill,
            anchor: Anchor::Start,
            mono: false,
            spacing: 0.0,
            opacity: 1.0,
        }
    }
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    pub fn end(mut self) -> Self {
        self.anchor = Anchor::End;
        self
    }
    pub fn middle(mut self) -> Self {
        self.anchor = Anchor::Middle;
        self
    }
    pub fn spacing(mut self, s: f64) -> Self {
        self.spacing = s;
        self
    }
    pub fn opacity(mut self, o: f64) -> Self {
        self.opacity = o;
        self
    }
}

/// Fill and stroke of a shape.
#[derive(Clone, Copy, Default)]
pub struct Paint<'a> {
    pub fill: Option<&'a str>,
    pub stroke: Option<&'a str>,
    pub width: f64,
    pub opacity: f64,
}

impl<'a> Paint<'a> {
    pub fn fill(c: &'a str) -> Self {
        Paint {
            fill: Some(c),
            opacity: 1.0,
            ..Default::default()
        }
    }
    pub fn stroke(c: &'a str, width: f64) -> Self {
        Paint {
            stroke: Some(c),
            width,
            opacity: 1.0,
            ..Default::default()
        }
    }
    pub fn both(fill: &'a str, stroke: &'a str, width: f64) -> Self {
        Paint {
            fill: Some(fill),
            stroke: Some(stroke),
            width,
            opacity: 1.0,
        }
    }
    pub fn opacity(mut self, o: f64) -> Self {
        self.opacity = o;
        self
    }
    fn attrs(&self) -> String {
        let mut s = String::new();
        match self.fill {
            Some(f) => {
                let _ = write!(s, " fill=\"{f}\"");
            }
            None => s.push_str(" fill=\"none\""),
        }
        if let Some(c) = self.stroke {
            let _ = write!(s, " stroke=\"{c}\" stroke-width=\"{}\"", n(self.width));
        }
        if self.opacity < 1.0 {
            let _ = write!(s, " opacity=\"{}\"", n(self.opacity));
        }
        s
    }
}

/// The document being built.
pub struct Svg {
    pub width: u32,
    pub height: u32,
    defs: String,
    body: String,
}

impl Svg {
    pub fn new(width: u32, height: u32) -> Self {
        Svg {
            width,
            height,
            defs: String::new(),
            body: String::new(),
        }
    }

    /// Add markup to `<defs>` (gradients, clip paths).
    pub fn def(&mut self, markup: &str) {
        self.defs.push_str(markup);
        self.defs.push('\n');
    }

    /// Add markup as is. Callers pass only text they built with `esc` and `n`.
    pub fn raw(&mut self, markup: &str) {
        self.body.push_str(markup);
        self.body.push('\n');
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, rx: f64, p: Paint) {
        let r = if rx > 0.0 {
            format!(" rx=\"{}\"", n(rx))
        } else {
            String::new()
        };
        let m = format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{r}{}/>",
            n(x),
            n(y),
            n(w),
            n(h),
            p.attrs()
        );
        self.raw(&m);
    }

    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, color: &str, width: f64) {
        self.line_dash(x1, y1, x2, y2, color, width, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line_dash(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        color: &str,
        width: f64,
        dash: Option<&str>,
    ) {
        let d = dash.map_or(String::new(), |d| format!(" stroke-dasharray=\"{d}\""));
        let m = format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{color}\" stroke-width=\"{}\"{d}/>",
            n(x1),
            n(y1),
            n(x2),
            n(y2),
            n(width)
        );
        self.raw(&m);
    }

    pub fn path(&mut self, d: &str, p: Paint) {
        let m = format!("<path d=\"{d}\"{}/>", p.attrs());
        self.raw(&m);
    }

    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, p: Paint) {
        let m = format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{}/>",
            n(cx),
            n(cy),
            n(r),
            p.attrs()
        );
        self.raw(&m);
    }

    pub fn text(&mut self, x: f64, y: f64, s: &str, t: Text) {
        let family = if t.mono { "Geist Mono" } else { "Geist" };
        let anchor = match t.anchor {
            Anchor::Start => "",
            Anchor::Middle => " text-anchor=\"middle\"",
            Anchor::End => " text-anchor=\"end\"",
        };
        let spacing = if t.spacing != 0.0 {
            format!(" letter-spacing=\"{}\"", n(t.spacing))
        } else {
            String::new()
        };
        let opacity = if t.opacity < 1.0 {
            format!(" opacity=\"{}\"", n(t.opacity))
        } else {
            String::new()
        };
        let m = format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"{family}\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"{anchor}{spacing}{opacity}>{}</text>",
            n(x),
            n(y),
            n(t.size),
            t.weight,
            t.fill,
            esc(s)
        );
        self.raw(&m);
    }

    /// One line of text in several colours: `(text, fill)` runs, each after the
    /// first moved right by `gap` pixels. Font size and weight come from `t`.
    pub fn spans(&mut self, x: f64, y: f64, runs: &[(String, &str)], gap: f64, t: Text) {
        let family = if t.mono { "Geist Mono" } else { "Geist" };
        let mut m = format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"{family}\" font-size=\"{}\" font-weight=\"{}\">",
            n(x),
            n(y),
            n(t.size),
            t.weight
        );
        for (i, (s, fill)) in runs.iter().enumerate() {
            let dx = if i > 0 {
                format!(" dx=\"{}\"", n(gap))
            } else {
                String::new()
            };
            let _ = write!(m, "<tspan fill=\"{fill}\"{dx}>{}</tspan>", esc(s));
        }
        m.push_str("</text>");
        self.raw(&m);
    }

    /// Open a group; close it with [`Svg::end`].
    pub fn group(&mut self, attrs: &str) {
        let m = format!("<g {attrs}>");
        self.raw(&m);
    }

    pub fn end(&mut self) {
        self.raw("</g>");
    }

    /// The finished document.
    pub fn finish(self) -> String {
        let defs = if self.defs.is_empty() {
            String::new()
        } else {
            format!("<defs>\n{}</defs>\n", self.defs)
        };
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{defs}{}</svg>\n",
            self.body,
            w = self.width,
            h = self.height
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short_and_stable() {
        assert_eq!(n(1.0), "1");
        assert_eq!(n(1.005), "1");
        assert_eq!(n(1.256), "1.26");
        assert_eq!(n(-0.001), "0");
        assert_eq!(n(100.0), "100");
        assert_eq!(n(0.5), "0.5");
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(esc("a<b>&\"'"), "a&lt;b&gt;&amp;&quot;&#39;");
        let mut s = Svg::new(10, 10);
        s.text(0.0, 0.0, "<script>", Text::new(10.0, 400, "#000"));
        assert!(s.finish().contains("&lt;script&gt;"));
    }
}
