//! SVG pages to one PDF, in Rust, with no browser. Each page is an SVG whose units are PDF
//! points (A4 is 595 by 842). Text stays text: Geist is embedded as a subset, so the PDF is
//! selectable and small. The output has no clock in it, so the same pages give the same bytes.

use crate::raster::{BOLD, MONO, REGULAR, RenderError, SEMIBOLD};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, TextStr};
use std::collections::HashMap;
use svg2pdf::usvg;

/// A4 in points.
pub const A4: (u32, u32) = (595, 842);

fn options() -> usvg::Options<'static> {
    let mut opt = usvg::Options::default();
    {
        let db = opt.fontdb_mut();
        for f in [REGULAR, SEMIBOLD, BOLD, MONO] {
            db.load_font_data(f.to_vec());
        }
        db.set_sans_serif_family("Geist");
        db.set_monospace_family("Geist Mono");
    }
    opt.font_family = "Geist".into();
    opt
}

/// One PDF with a page per SVG, in order. `title` goes in the document info.
pub fn from_svgs(pages: &[String], title: &str) -> Result<Vec<u8>, RenderError> {
    if pages.is_empty() || pages.len() > 100 {
        return Err(RenderError::TooLarge);
    }
    let opt = options();
    let mut next = 1i32;
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let (catalog_id, tree_id, info_id) = (alloc(), alloc(), alloc());
    let mut pdf = Pdf::new();
    let mut kids = Vec::with_capacity(pages.len());
    for svg in pages {
        let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| RenderError::Svg(e.to_string()))?;
        let (chunk, root) = svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default())
            .map_err(|e| RenderError::Svg(format!("{e:?}")))?;
        let mut map: HashMap<Ref, Ref> = HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(&mut alloc));
        let root = map
            .get(&root)
            .copied()
            .ok_or(RenderError::Svg("no root".into()))?;
        let (page_id, content_id) = (alloc(), alloc());
        let (w, h) = (tree.size().width(), tree.size().height());
        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, w, h));
        page.parent(tree_id);
        page.contents(content_id);
        page.resources().x_objects().pair(Name(b"P0"), root);
        page.finish();
        let mut content = Content::new();
        content
            .transform([w, 0.0, 0.0, h, 0.0, 0.0])
            .x_object(Name(b"P0"));
        pdf.stream(content_id, &content.finish());
        pdf.extend(&chunk);
        kids.push(page_id);
    }
    pdf.catalog(catalog_id).pages(tree_id);
    pdf.pages(tree_id)
        .kids(kids.iter().copied())
        .count(kids.len() as i32);
    let mut info = pdf.document_info(info_id);
    info.title(TextStr(title)).producer(TextStr("Fnchain"));
    info.finish();
    Ok(pdf.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(text: &str) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"595\" height=\"842\" viewBox=\"0 0 595 842\"><rect width=\"595\" height=\"842\" fill=\"#fff\"/><text x=\"40\" y=\"80\" font-family=\"Geist\" font-size=\"20\" font-weight=\"700\">{text}</text></svg>"
        )
    }

    #[test]
    fn pages_become_pdf_pages_and_bytes_repeat() {
        let pages = vec![page("Hóa đơn Nguyễn Văn Ấ"), page("Page two")];
        let a = from_svgs(&pages, "Test").unwrap();
        assert!(a.starts_with(b"%PDF-"));
        let count = a.windows(11).filter(|w| *w == b"/Type /Page").count();
        assert!(count >= 2, "{count}");
        assert_eq!(a, from_svgs(&pages, "Test").unwrap());
        assert!(a.len() < 120_000, "{}", a.len());
        assert_eq!(from_svgs(&[], "x").unwrap_err(), RenderError::TooLarge);
    }
}
