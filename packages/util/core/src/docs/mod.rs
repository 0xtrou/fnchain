//! Document APIs: invoice, receipt and statement. Each one lays its pages out as SVG in PDF points
//! (`layout.rs`) and `shared/render` turns the pages into a PDF in Rust, with no browser. The
//! PDF has no clock in it, so a vector can pin its bytes.

pub mod dec;
pub mod invoice;
pub mod layout;
pub mod pay;
pub mod receipt;
pub mod statement;

use crate::errors::{INVALID_DOCUMENT, RENDER_FAILED};
use base64::Engine as _;
use layout::{Doc, INK, MUTED, MX};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_render::svg::Text;

pub use dec::Dec;

/// A person or company on a document.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Party {
    /// At most 80 characters.
    pub name: String,
    /// Up to 3 lines separated by `\n`, at most 200 characters in all.
    pub address: Option<String>,
    /// At most 80 characters.
    pub email: Option<String>,
    /// Tax or company id, at most 40 characters.
    pub tax_id: Option<String>,
}

/// The PDF.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PdfFile {
    /// Always `application/pdf`.
    pub content_type: String,
    /// Always `base64`.
    pub encoding: String,
    /// Size of the PDF in bytes.
    pub bytes: u32,
    /// Number of A4 pages.
    pub pages: u32,
    /// SHA-256 of the PDF bytes, hex. The same input always gives the same value.
    pub sha256: String,
    /// The use this document is for. The same text is printed on every page.
    pub disclaimer: String,
    /// The PDF, base64.
    pub data: String,
}

/// The PDF bytes of finished pages.
pub fn pdf_bytes(pages: &[String], title: &str) -> Result<Vec<u8>, ApiError> {
    snapfzz_shared_render::pdf::from_svgs(pages, title)
        .map_err(|e| ApiError::new(&RENDER_FAILED, e.to_string()))
}

/// Turn finished pages into the PDF the API returns.
pub fn pdf_file(pages: &[String], title: &str) -> Result<PdfFile, ApiError> {
    let pdf = pdf_bytes(pages, title)?;
    Ok(PdfFile {
        content_type: "application/pdf".into(),
        encoding: "base64".into(),
        bytes: pdf.len() as u32,
        pages: pages.len() as u32,
        sha256: hex::encode(Sha256::digest(&pdf)),
        disclaimer: snapfzz_shared_render::brand::DISCLAIMER.to_string(),
        data: base64::engine::general_purpose::STANDARD.encode(&pdf),
    })
}

pub fn invalid(field: &str, msg: impl Into<String>) -> ApiError {
    ApiError::new(&INVALID_DOCUMENT, msg).with_field(field)
}

/// Required text: trimmed, 1 to `max` characters, no control characters except `\n` when `lines` > 1.
pub fn text(field: &str, s: &str, max: usize, lines: usize) -> Result<String, ApiError> {
    let t = s.trim();
    let line_count = t.split('\n').count();
    let bad = t.is_empty()
        || t.chars().count() > max
        || line_count > lines
        || t.chars().any(|c| c.is_control() && c != '\n');
    if bad {
        return Err(invalid(
            field,
            format!(
                "{field} must be 1 to {max} characters{}.",
                if lines > 1 {
                    format!(" in up to {lines} lines")
                } else {
                    String::new()
                }
            ),
        ));
    }
    Ok(t.to_string())
}

pub fn opt_text(
    field: &str,
    s: &Option<String>,
    max: usize,
    lines: usize,
) -> Result<Option<String>, ApiError> {
    s.as_deref().map(|v| text(field, v, max, lines)).transpose()
}

pub fn dec(field: &str, n: &crate::num::Num) -> Result<Dec, ApiError> {
    let t = n.text(field)?;
    Dec::parse(&t).ok_or_else(|| crate::num::bad(field))
}

/// A party's lines at the cursor column `x`, `width` wide. Returns the height used.
pub fn party(d: &mut Doc, x: f64, width: f64, p: &Party) -> Result<f64, ApiError> {
    let top = d.y;
    d.text(
        x,
        top + 12.0,
        &text("name", &p.name, 80, 1)?,
        Text::new(11.5, 600, INK),
    );
    d.y = top + 16.0;
    if let Some(a) = opt_text("address", &p.address, 200, 3)? {
        let h = d.paragraph(x, &a, width, Text::new(9.5, 400, MUTED), 13.0);
        d.y += h;
    }
    if let Some(e) = opt_text("email", &p.email, 80, 1)? {
        let h = d.paragraph(x, &e, width, Text::new(9.5, 400, MUTED), 13.0);
        d.y += h;
    }
    if let Some(t) = opt_text("tax_id", &p.tax_id, 40, 1)? {
        let h = d.paragraph(
            x,
            &t,
            width,
            Text::new(8.5, 500, layout::FAINT).mono(),
            13.0,
        );
        d.y += h;
    }
    let used = d.y - top;
    d.y = top;
    Ok(used)
}

/// Left edge of the second column on a page.
pub const COL2: f64 = layout::W / 2.0 + 8.0;

pub fn right_edge() -> f64 {
    layout::W - MX
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_rules() {
        assert!(text("f", "a\nb", 10, 2).is_ok());
        assert!(text("f", "a\nb", 10, 1).is_err());
        assert!(text("f", " ", 10, 1).is_err());
        assert!(text("f", "a\u{7}", 10, 1).is_err());
    }

    #[test]
    fn pdf_file_is_stable() {
        let page = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"595\" height=\"842\"><rect width=\"10\" height=\"10\"/></svg>".to_string();
        let a = pdf_file(std::slice::from_ref(&page), "T").unwrap();
        assert_eq!(a.sha256, pdf_file(&[page], "T").unwrap().sha256);
        assert_eq!(a.pages, 1);
    }
}
