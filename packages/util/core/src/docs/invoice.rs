//! `multi.invoice.render`: invoice details to a PDF with payment URIs and QR codes.

use super::layout::{self, Cell, Col, Doc, INK, MUTED, MX, W};
use super::pay::{PayTo, PaymentUri, uri};
use super::{COL2, Dec, Party, PdfFile, dec, invalid, opt_text, party, pdf_file, right_edge, text};
use crate::num::Num;
use crate::time;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Api, Ctx};
use snapfzz_shared_render::svg::{Paint, Text};

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// What is billed, at most 120 characters.
    pub description: String,
    /// Quantity, a decimal string above zero.
    pub quantity: Num,
    /// Price of one unit in the invoice currency, a decimal string.
    pub unit_price: Num,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InvoiceIn {
    /// Invoice number, at most 32 characters.
    pub number: String,
    /// Issue date, Unix milliseconds.
    pub issue_date: i64,
    /// Due date, Unix milliseconds.
    pub due_date: Option<i64>,
    pub seller: Party,
    pub buyer: Party,
    /// Currency code or asset, such as `USD` or `USDC`. At most 8 characters.
    pub currency: String,
    /// Decimals of every amount on the invoice, 0 to 8. Default 2.
    pub decimals: Option<u8>,
    /// 1 to 100 lines.
    pub items: Vec<Item>,
    /// Discount in the invoice currency, taken off before tax.
    pub discount: Option<Num>,
    /// Tax rate in percent, such as `"8.5"`.
    pub tax_percent: Option<Num>,
    /// Name of the tax, such as `VAT`. Default `Tax`. At most 24 characters.
    pub tax_label: Option<String>,
    /// The total you expect. The call fails when it is not equal to the computed total.
    pub total: Option<Num>,
    /// Free text under the totals, at most 500 characters in up to 6 lines.
    pub notes: Option<String>,
    /// Up to 6 ways to pay. Each becomes a payment URI and a QR code.
    pub payment: Option<Vec<PayTo>>,
    /// Footer text for accounts with the white-label perk. Ignored for others.
    pub brand_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InvoiceOut {
    pub file: PdfFile,
    pub subtotal: String,
    pub discount: String,
    pub tax: String,
    pub total: String,
    pub payment_uris: Vec<PaymentUri>,
}

fn show(d: Dec, dp: u32) -> Result<String, ApiError> {
    d.round(dp).map(Dec::grouped).ok_or_else(too_large)
}

fn too_large() -> ApiError {
    invalid("items", "The amounts are too large to add up.")
}

/// The invoice pages and the numbers the API returns. The `file` field is filled by the caller.
pub fn compose(i: &InvoiceIn, white_label: bool) -> Result<(Vec<String>, InvoiceOut), ApiError> {
    let currency = text("currency", &i.currency, 8, 1)?;
    let dp = u32::from(i.decimals.unwrap_or(2));
    if dp > 8 {
        return Err(invalid("decimals", "decimals must be 0 to 8."));
    }
    if i.items.is_empty() || i.items.len() > 100 {
        return Err(invalid("items", "An invoice has 1 to 100 lines."));
    }
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    let mut subtotal = Dec::ZERO;
    for (n, it) in i.items.iter().enumerate() {
        let qty = dec("quantity", &it.quantity)?;
        let price = dec("unit_price", &it.unit_price)?;
        if qty.m <= 0 || price.is_negative() {
            return Err(invalid(
                "items",
                format!(
                    "line {}: quantity must be above zero and the price not negative.",
                    n + 1
                ),
            ));
        }
        let line = qty
            .times(price)
            .and_then(|l| l.round(dp))
            .ok_or_else(too_large)?;
        subtotal = subtotal.plus(line).ok_or_else(too_large)?;
        rows.push(vec![
            Cell::new(text("description", &it.description, 120, 1)?),
            Cell::new(qty.grouped()).mono(),
            Cell::new(show(price, dp)?).mono(),
            Cell::new(show(line, dp)?).mono(),
        ]);
    }
    let discount = match &i.discount {
        Some(d) => dec("discount", d)?,
        None => Dec::ZERO,
    };
    if discount.is_negative() || discount.compare(subtotal).is_gt() {
        return Err(invalid(
            "discount",
            "discount must be between zero and the subtotal.",
        ));
    }
    let taxable = subtotal.minus(discount).ok_or_else(too_large)?;
    let pct = match &i.tax_percent {
        Some(p) => dec("tax_percent", p)?,
        None => Dec::ZERO,
    };
    if pct.is_negative() || pct.compare(Dec::parse("100").unwrap_or(Dec::ZERO)).is_gt() {
        return Err(invalid("tax_percent", "tax_percent must be 0 to 100."));
    }
    let tax = taxable
        .times(pct)
        .and_then(|t| t.times(Dec { m: 1, dp: 2 }))
        .and_then(|t| t.round(dp))
        .ok_or_else(too_large)?;
    let total = taxable
        .plus(tax)
        .and_then(|t| t.round(dp))
        .ok_or_else(too_large)?;
    if let Some(expected) = &i.total
        && dec("total", expected)?
            .round(dp)
            .map(|e| e.compare(total).is_ne())
            .unwrap_or(true)
    {
        return Err(invalid(
            "total",
            format!(
                "total does not match: the lines, discount and tax add up to {}.",
                total.text()
            ),
        ));
    }

    let uris: Vec<PaymentUri> = match &i.payment {
        None => Vec::new(),
        Some(p) if p.len() <= 6 => p
            .iter()
            .map(|m| {
                text("asset", &m.asset, 12, 1)?;
                uri(m).map_err(|e| invalid("payment", e))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(invalid("payment", "At most 6 payment methods.")),
    };
    let number = text("number", &i.number, 32, 1)?;
    let tax_label = opt_text("tax_label", &i.tax_label, 24, 1)?.unwrap_or_else(|| "Tax".into());
    let notes = opt_text("notes", &i.notes, 500, 6)?;
    let brand = opt_text("brand_name", &i.brand_name, 24, 1)?;

    let mut d = Doc::new(white_label, brand);
    d.title("Invoice");
    let right = right_edge();
    d.text(right, 64.0, &number, Text::new(10.0, 500, INK).mono().end());
    d.text(
        right,
        80.0,
        &format!("Issued {}", time::date_long(i.issue_date)),
        Text::new(9.5, 400, MUTED).end(),
    );
    if let Some(due) = i.due_date {
        d.text(
            right,
            94.0,
            &format!("Due {}", time::date_long(due)),
            Text::new(9.5, 400, MUTED).end(),
        );
    }

    d.y = 128.0;
    d.label(MX, d.y, "From");
    d.label(COL2, d.y, "Bill to");
    d.y += 12.0;
    let width = W / 2.0 - MX - 16.0;
    let (h1, h2) = (
        party(&mut d, MX, width, &i.seller)?,
        party(&mut d, COL2, width, &i.buyer)?,
    );
    d.y += h1.max(h2) + 26.0;

    let cols = [
        Col {
            x: MX,
            width: 250.0,
            right: false,
            label: "Description".into(),
        },
        Col {
            x: 310.0,
            width: 50.0,
            right: true,
            label: "Qty".into(),
        },
        Col {
            x: 370.0,
            width: 80.0,
            right: true,
            label: "Unit price".into(),
        },
        Col {
            x: 460.0,
            width: right - 460.0,
            right: true,
            label: format!("Amount ({currency})"),
        },
    ];
    layout::table(&mut d, &cols, rows);

    let mut lines: Vec<(String, String)> = vec![("Subtotal".into(), show(subtotal, dp)?)];
    if discount.m != 0 {
        lines.push(("Discount".into(), format!("-{}", show(discount, dp)?)));
    }
    if pct.m != 0 {
        lines.push((format!("{tax_label} ({}%)", pct.text()), show(tax, dp)?));
    }
    d.ensure(lines.len() as f64 * 20.0 + 40.0);
    d.y += 12.0;
    for (label, value) in &lines {
        d.text(330.0, d.y + 12.0, label, Text::new(9.5, 400, MUTED));
        d.text(
            right,
            d.y + 12.0,
            value,
            Text::new(9.5, 500, INK).mono().end(),
        );
        d.y += 20.0;
    }
    d.rule(d.y + 2.0, INK, 1.0);
    d.text(330.0, d.y + 22.0, "Total due", Text::new(12.0, 700, INK));
    d.text(
        right,
        d.y + 22.0,
        &format!("{} {currency}", show(total, dp)?),
        Text::new(12.0, 700, INK).mono().end(),
    );
    d.y += 44.0;

    if !uris.is_empty() {
        d.ensure(30.0 + 124.0);
        d.label(MX, d.y + 8.0, "Pay with crypto");
        d.y += 18.0;
        for u in &uris {
            let text_w = right - 12.0 - (MX + 126.0);
            let uri_lines = d.wrap(&u.uri, text_w, 7.6, 500, true);
            let box_h = (60.0 + uri_lines.len() as f64 * 10.5 + 14.0).max(120.0);
            d.ensure(box_h + 10.0);
            let top = d.y;
            d.svg().rect(
                MX,
                top,
                right - MX,
                box_h,
                8.0,
                Paint::stroke(layout::LINE, 0.75),
            );
            layout::qr(d.svg(), MX + 12.0, top + 12.0, 96.0, &u.uri);
            let chip = d.m.width(&u.chain, 7.5, 600, false) + 14.0;
            d.svg().rect(
                MX + 126.0,
                top + 14.0,
                chip,
                15.0,
                7.5,
                Paint::stroke(layout::LINE, 0.75),
            );
            d.text(MX + 133.0, top + 24.5, &u.chain, Text::new(7.5, 600, MUTED));
            let amount = Dec::parse(&u.amount)
                .map(Dec::grouped)
                .unwrap_or_else(|| u.amount.clone());
            d.text(
                MX + 126.0,
                top + 48.0,
                &format!("{amount} {}", u.asset),
                Text::new(12.0, 600, INK),
            );
            for (n, l) in uri_lines.iter().enumerate() {
                d.text(
                    MX + 126.0,
                    top + 66.0 + n as f64 * 10.5,
                    l,
                    Text::new(7.6, 500, MUTED).mono(),
                );
            }
            d.y += box_h + 10.0;
        }
    }
    if let Some(n) = notes {
        d.y += 10.0;
        let lines = d.wrap(&n, right - MX, 9.5, 400, false);
        d.ensure(lines.len() as f64 * 13.0 + 10.0);
        let h = d.paragraph(MX, &n, right - MX, Text::new(9.5, 400, MUTED), 13.0);
        d.y += h;
    }
    let out = InvoiceOut {
        file: PdfFile {
            content_type: String::new(),
            encoding: String::new(),
            bytes: 0,
            pages: 0,
            sha256: String::new(),
            disclaimer: String::new(),
            data: String::new(),
        },
        subtotal: subtotal.round(dp).map(Dec::text).unwrap_or_default(),
        discount: discount.round(dp).map(Dec::text).unwrap_or_default(),
        tax: tax.text(),
        total: total.text(),
        payment_uris: uris,
    };

    Ok((d.finish(), out))
}

async fn render(i: InvoiceIn, ctx: Ctx) -> Result<InvoiceOut, ApiError> {
    let (pages, mut out) = compose(&i, ctx.white_label)?;
    out.file = pdf_file(&pages, &format!("Invoice {}", i.number.trim()))?;
    Ok(out)
}

pub fn render_v1() -> Api {
    Api::builder::<InvoiceIn, InvoiceOut>("multi.invoice.render", "1.0.0")
        .summary("Invoice details to a PDF with payment links and QR codes")
        .description(
            "Lays out an A4 invoice from lines, discount and tax, checks the total to the last digit, and returns it as a PDF built in the Worker. \
             Each payment method becomes a wallet URI (EIP-681, Solana Pay, BIP-21 or TON) and a QR code on the page. \
             The response also lists the URIs, so a payment page can use them. The same input gives the same PDF bytes. For analytics, research and educational use only; not for legal, tax or accounting use.",
        )
        .errors(&[
            &crate::errors::INVALID_DOCUMENT,
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.invoice.render.v1.json"))
        .handler_async(render)
}
