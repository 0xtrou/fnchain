//! Every string a caller sends is text on the page, never markup. The pages are SVG, which a
//! browser or a PDF reader may open.

use super::invoice::{InvoiceIn, compose};

#[test]
fn hostile_strings_stay_text_in_every_page() {
    let evil = r#"</text><script>alert(1)</script><a onload="x" href='javascript:1'>"#;
    let input: InvoiceIn = serde_json::from_value(serde_json::json!({
        "number": "</text><script>1",
        "issue_date": 1_796_083_200_000_i64,
        "seller": { "name": evil, "address": evil, "email": evil, "tax_id": "<script>1" },
        "buyer": { "name": evil, "address": evil, "email": evil, "tax_id": "<script>1" },
        "currency": "USD",
        "items": [{ "description": evil, "quantity": "1", "unit_price": "10.00" }],
        "tax_label": "<b onload=1>",
        "notes": evil,
        "brand_name": "<b onload=1>",
    }))
    .unwrap();
    let (pages, _) = compose(&input, true).expect("a valid invoice");
    assert!(!pages.is_empty());
    for page in &pages {
        for bad in ["<script", "<a ", "<b ", "onload=\"x\"", "href='javascript"] {
            assert!(!page.contains(bad), "{bad} reached the page");
        }
        assert!(
            page.contains("&lt;script&gt;"),
            "the text is shown, escaped"
        );
    }
}
