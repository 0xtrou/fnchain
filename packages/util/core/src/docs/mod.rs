//! Document APIs (`browser-run`): invoice, receipt and statement. Each one composes an
//! HTML page here, as a pure function of its input, and the Worker's browser turns it into
//! a PDF. Golden vectors pin the HTML, which is what the browser receives.

pub mod dec;
pub mod invoice;
pub mod pay;
pub mod receipt;
pub mod statement;

use crate::errors::INVALID_DOCUMENT;
use base64::Engine as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_render::raster::{BOLD, MONO, REGULAR, SEMIBOLD};
use snapfzz_shared_render::svg::esc;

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
    /// SHA-256 of the PDF bytes, hex. A browser stamps each PDF with the time it was made, so this changes between calls.
    pub sha256: String,
    /// SHA-256 of the HTML sent to the browser, hex. The same input always gives the same value.
    pub html_sha256: String,
    /// The PDF, base64.
    pub data: String,
}

pub fn pdf_file(pdf: &[u8], html: &str) -> PdfFile {
    PdfFile {
        content_type: "application/pdf".into(),
        encoding: "base64".into(),
        bytes: pdf.len() as u32,
        sha256: hex::encode(Sha256::digest(pdf)),
        html_sha256: hex::encode(Sha256::digest(html.as_bytes())),
        data: base64::engine::general_purpose::STANDARD.encode(pdf),
    }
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

/// Text with line breaks, safe for HTML.
pub fn multiline(s: &str) -> String {
    s.split('\n').map(esc).collect::<Vec<_>>().join("<br>")
}

pub fn party_html(p: &Party) -> Result<String, ApiError> {
    let mut out = format!(
        "<div class=\"name\">{}</div>",
        esc(&text("name", &p.name, 80, 1)?)
    );
    if let Some(a) = opt_text("address", &p.address, 200, 3)? {
        out.push_str(&format!("<div>{}</div>", multiline(&a)));
    }
    if let Some(e) = opt_text("email", &p.email, 80, 1)? {
        out.push_str(&format!("<div>{}</div>", esc(&e)));
    }
    if let Some(t) = opt_text("tax_id", &p.tax_id, 40, 1)? {
        out.push_str(&format!("<div class=\"mono muted\">{}</div>", esc(&t)));
    }
    Ok(out)
}

fn font_face(family: &str, weight: u16, bytes: &[u8]) -> String {
    format!(
        "@font-face{{font-family:'{family}';font-weight:{weight};src:url(data:font/ttf;base64,{}) format('truetype')}}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

const CSS: &str = "@page{size:A4;margin:0}*{box-sizing:border-box}html,body{margin:0;padding:0}\
body{font-family:Geist,'Helvetica Neue',Arial,sans-serif;color:#0A0A0A;font-size:10.5pt;line-height:1.45;-webkit-print-color-adjust:exact;print-color-adjust:exact}\
.sheet{width:210mm;min-height:297mm;padding:16mm 16mm 22mm;position:relative}\
.bar{height:4px;background:#FF9900;border-radius:2px;width:44px;margin-bottom:14px}\
h1{font-size:28pt;line-height:1.1;margin:0;font-weight:700;letter-spacing:-0.5px}\
.head{display:flex;justify-content:space-between;align-items:flex-start;margin-bottom:22px}\
.meta{text-align:right;font-size:10pt;color:#5C5C5C}.meta b{color:#0A0A0A;font-weight:600}\
.cols{display:flex;gap:28px;margin-bottom:22px}.col{flex:1}\
.label{font-size:8pt;font-weight:600;letter-spacing:1.4px;text-transform:uppercase;color:#8F8F8F;margin-bottom:6px}\
.name{font-weight:600;font-size:11.5pt}.muted{color:#5C5C5C}\
.mono{font-family:'Geist Mono',ui-monospace,Menlo,monospace;font-size:9pt}\
table{width:100%;border-collapse:collapse}th{font-size:8pt;font-weight:600;letter-spacing:1.2px;text-transform:uppercase;color:#8F8F8F;text-align:left;padding:8px 0;border-bottom:1px solid #0A0A0A}\
td{padding:9px 0;border-bottom:1px solid #EAEAEA;vertical-align:top}.r{text-align:right}.num{font-family:'Geist Mono',ui-monospace,Menlo,monospace;font-size:9.5pt;white-space:nowrap}\
.totals{margin-left:auto;width:62%;margin-top:14px}.totals td{border:0;padding:4px 0}.totals .grand td{border-top:1px solid #0A0A0A;padding-top:9px;font-weight:700;font-size:12.5pt}\
.box{border:1px solid #EAEAEA;border-radius:10px;padding:12px 14px}\
.pay{display:flex;gap:16px;align-items:center;margin-top:10px;page-break-inside:avoid}.pay svg{width:34mm;height:34mm;flex:none;border:1px solid #EAEAEA;border-radius:8px}\
.uri{word-break:break-all;color:#5C5C5C}.pill{display:inline-block;border:1px solid #EAEAEA;border-radius:99px;padding:1px 8px;font-size:8pt;font-weight:600;color:#5C5C5C}\
.notes{margin-top:18px;color:#5C5C5C;white-space:pre-wrap}\
.foot{position:absolute;left:16mm;right:16mm;bottom:10mm;display:flex;justify-content:space-between;font-size:8pt;color:#8F8F8F;border-top:1px solid #EAEAEA;padding-top:6px}\
.pos{color:#15803D}.neg{color:#B91C1C}";

/// A whole A4 page around `body`, with the Geist fonts inline and a footer line.
pub fn page(title: &str, body: &str, white_label: bool, brand: Option<&str>) -> String {
    let faces = [
        font_face("Geist", 400, REGULAR),
        font_face("Geist", 600, SEMIBOLD),
        font_face("Geist", 700, BOLD),
        font_face("Geist Mono", 500, MONO),
    ]
    .concat();
    let foot = if white_label {
        brand
            .map(|b| {
                format!(
                    "<div class=\"foot\"><span>{}</span><span></span></div>",
                    esc(b)
                )
            })
            .unwrap_or_default()
    } else {
        "<div class=\"foot\"><span>Made with Snapfzz</span><span>snapfzz.com</span></div>"
            .to_string()
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title><style>{faces}{CSS}</style></head><body><div class=\"sheet\">{body}{foot}</div></body></html>",
        esc(title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_is_self_contained_and_stable() {
        let a = page("Invoice", "<p>x</p>", false, None);
        assert_eq!(a, page("Invoice", "<p>x</p>", false, None));
        assert!(a.contains("Made with Snapfzz") && a.contains("base64,"));
        assert!(!a.contains("src=\"http") && !a.contains("<link"));
        let w = page("Invoice", "<p>x</p>", true, Some("Acme <Desk>"));
        assert!(!w.contains("snapfzz.com") && w.contains("Acme &lt;Desk&gt;"));
    }

    #[test]
    fn text_rules() {
        assert!(text("f", "a\nb", 10, 2).is_ok());
        assert!(text("f", "a\nb", 10, 1).is_err());
        assert!(text("f", " ", 10, 1).is_err());
        assert!(text("f", "a\u{7}", 10, 1).is_err());
        assert_eq!(multiline("a<b\nc"), "a&lt;b<br>c");
    }
}
