//! SVG to PNG with resvg and the embedded Geist fonts. No system fonts, no
//! external images: the document can only use what is in this crate.

use resvg::{tiny_skia, usvg};
use std::sync::{Arc, OnceLock};

/// Largest image, in pixels on either side, after scaling.
pub const MAX_SIDE: u32 = 4096;

pub const REGULAR: &[u8] = include_bytes!("../fonts/Geist-Regular.ttf");
pub const SEMIBOLD: &[u8] = include_bytes!("../fonts/Geist-SemiBold.ttf");
pub const BOLD: &[u8] = include_bytes!("../fonts/Geist-Bold.ttf");
pub const MONO: &[u8] = include_bytes!("../fonts/GeistMono-Medium.ttf");

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    #[error("scale must be 1 or 2")]
    BadScale,
    #[error("the image is larger than {MAX_SIDE} pixels")]
    TooLarge,
    #[error("svg: {0}")]
    Svg(String),
    #[error("png: {0}")]
    Png(String),
}

fn fonts() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        for f in [REGULAR, SEMIBOLD, BOLD, MONO] {
            db.load_font_data(f.to_vec());
        }
        db.set_sans_serif_family("Geist");
        db.set_monospace_family("Geist Mono");
        Arc::new(db)
    })
    .clone()
}

/// Rasterize `svg` at `scale` (1 or 2). Returns the PNG bytes, width and height.
pub fn png(svg: &str, scale: u32) -> Result<(Vec<u8>, u32, u32), RenderError> {
    if !(1..=2).contains(&scale) {
        return Err(RenderError::BadScale);
    }
    let opt = usvg::Options {
        fontdb: fonts(),
        font_family: "Geist".into(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| RenderError::Svg(e.to_string()))?;
    let size = tree.size();
    let (w, h) = (size.width() as u32 * scale, size.height() as u32 * scale);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(RenderError::TooLarge);
    }
    let mut pm = tiny_skia::Pixmap::new(w, h).ok_or(RenderError::TooLarge)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale as f32, scale as f32),
        &mut pm.as_mut(),
    );
    let bytes = pm
        .encode_png()
        .map_err(|e| RenderError::Png(e.to_string()))?;
    Ok((bytes, w, h))
}

/// Width in pixels of `text` set in Geist (or Geist Mono) at `size` and `weight`,
/// measured with the embedded fonts, so layout never guesses at glyph widths.
pub fn text_width(text: &str, size: f64, weight: u16, mono: bool) -> f64 {
    let family = if mono { "Geist Mono" } else { "Geist" };
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4000\" height=\"400\"><text x=\"0\" y=\"300\" font-family=\"{family}\" font-size=\"{size}\" font-weight=\"{weight}\">{}</text></svg>",
        crate::svg::esc(text)
    );
    let opt = usvg::Options {
        fontdb: fonts(),
        font_family: "Geist".into(),
        ..Default::default()
    };
    usvg::Tree::from_str(&doc, &opt)
        .ok()
        .and_then(|t| t.root().abs_bounding_box())
        .map_or(text.chars().count() as f64 * size * 0.6, |b| {
            f64::from(b.width())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measuring_and_rendering() {
        let a = text_width("Orbit", 20.0, 700, false);
        let b = text_width("Orbit Orbit", 20.0, 700, false);
        assert!(a > 30.0 && a < 80.0, "{a}");
        assert!(b > a * 1.8, "{b} {a}");
        let mono = text_width("0000", 20.0, 500, true);
        assert!((mono - text_width("1111", 20.0, 500, true)).abs() < 4.0);
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"10\"><rect width=\"20\" height=\"10\" fill=\"#ff9900\"/></svg>";
        let (png, w, h) = png(svg, 2).unwrap();
        assert_eq!((w, h), (40, 20));
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(png, super::png(svg, 2).unwrap().0);
        assert_eq!(super::png(svg, 3).unwrap_err(), RenderError::BadScale);
    }
}
