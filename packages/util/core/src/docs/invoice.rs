//! `multi.invoice.render`: invoice details to a PDF with payment URIs and QR codes.

use super::pay::{PayTo, PaymentUri, qr_svg, uri};
use super::{Dec, Party, PdfFile, dec, invalid, opt_text, page, party_html, pdf_file, text};
use crate::num::Num;
use crate::time;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Api, Ctx};
use snapfzz_shared_render::svg::esc;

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

struct Money {
    dp: u32,
}

impl Money {
    fn show(&self, d: Dec) -> Result<String, ApiError> {
        d.round(self.dp)
            .map(Dec::grouped)
            .ok_or_else(|| invalid("items", "The amounts are too large to add up."))
    }
}

fn too_large() -> ApiError {
    invalid("items", "The amounts are too large to add up.")
}

pub fn compose(i: &InvoiceIn, white_label: bool) -> Result<(String, InvoiceOut), ApiError> {
    let currency = text("currency", &i.currency, 8, 1)?;
    let dp = u32::from(i.decimals.unwrap_or(2));
    if dp > 8 {
        return Err(invalid("decimals", "decimals must be 0 to 8."));
    }
    let money = Money { dp };
    if i.items.is_empty() || i.items.len() > 100 {
        return Err(invalid("items", "An invoice has 1 to 100 lines."));
    }
    let mut rows = String::new();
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
        rows.push_str(&format!(
            "<tr><td>{}</td><td class=\"r num\">{}</td><td class=\"r num\">{}</td><td class=\"r num\">{}</td></tr>",
            esc(&text("description", &it.description, 120, 1)?),
            qty.grouped(),
            money.show(price)?,
            money.show(line)?
        ));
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
    let mut dates = format!("<div>Issued <b>{}</b></div>", time::date_long(i.issue_date));
    if let Some(d) = i.due_date {
        dates.push_str(&format!("<div>Due <b>{}</b></div>", time::date_long(d)));
    }
    let mut totals = format!(
        "<tr><td class=\"muted\">Subtotal</td><td class=\"r num\">{}</td></tr>",
        money.show(subtotal)?
    );
    if discount.m != 0 {
        totals.push_str(&format!(
            "<tr><td class=\"muted\">Discount</td><td class=\"r num\">-{}</td></tr>",
            money.show(discount)?
        ));
    }
    if pct.m != 0 {
        totals.push_str(&format!(
            "<tr><td class=\"muted\">{} ({}%)</td><td class=\"r num\">{}</td></tr>",
            esc(&tax_label),
            pct.text(),
            money.show(tax)?
        ));
    }
    totals.push_str(&format!(
        "<tr class=\"grand\"><td>Total due</td><td class=\"r num\">{} {}</td></tr>",
        money.show(total)?,
        esc(&currency)
    ));
    let mut pay_html = String::new();
    if !uris.is_empty() {
        pay_html.push_str("<div class=\"label\" style=\"margin-top:22px\">Pay with crypto</div>");
        for u in &uris {
            let qr = qr_svg(&u.uri)
                .ok_or_else(|| invalid("payment", "A payment URI is too long for a QR code."))?;
            pay_html.push_str(&format!(
                "<div class=\"box pay\">{qr}<div><div><span class=\"pill\">{}</span> <b>{} {}</b></div><div class=\"mono uri\" style=\"margin-top:6px\">{}</div></div></div>",
                esc(&u.chain),
                esc(&u.amount),
                esc(&u.asset),
                esc(&u.uri)
            ));
        }
    }
    let notes = match opt_text("notes", &i.notes, 500, 6)? {
        Some(n) => format!("<div class=\"notes\">{}</div>", esc(&n)),
        None => String::new(),
    };
    let body = format!(
        "<div class=\"head\"><div><div class=\"bar\"></div><h1>Invoice</h1></div><div class=\"meta\"><div class=\"mono\"><b>{}</b></div>{dates}</div></div>\
         <div class=\"cols\"><div class=\"col\"><div class=\"label\">From</div>{}</div><div class=\"col\"><div class=\"label\">Bill to</div>{}</div></div>\
         <table><thead><tr><th>Description</th><th class=\"r\">Qty</th><th class=\"r\">Unit price</th><th class=\"r\">Amount ({})</th></tr></thead><tbody>{rows}</tbody></table>\
         <table class=\"totals\"><tbody>{totals}</tbody></table>{pay_html}{notes}",
        esc(&number),
        party_html(&i.seller)?,
        party_html(&i.buyer)?,
        esc(&currency)
    );
    let brand = opt_text("brand_name", &i.brand_name, 24, 1)?;
    let html = page(
        &format!("Invoice {number}"),
        &body,
        white_label,
        brand.as_deref(),
    );
    let out = InvoiceOut {
        file: super::pdf_file(&[], ""),
        subtotal: subtotal.round(dp).map(Dec::text).unwrap_or_default(),
        discount: discount.round(dp).map(Dec::text).unwrap_or_default(),
        tax: tax.text(),
        total: total.text(),
        payment_uris: uris,
    };
    Ok((html, out))
}

async fn render(i: InvoiceIn, ctx: Ctx) -> Result<InvoiceOut, ApiError> {
    let (html, mut out) = compose(&i, ctx.white_label)?;
    let pdf = ctx.pdf(html.clone()).await?;
    out.file = pdf_file(&pdf, &html);
    Ok(out)
}

pub fn render_v1() -> Api {
    Api::builder::<InvoiceIn, InvoiceOut>("multi.invoice.render", "1.0.0")
        .summary("Invoice details to a PDF with payment links and QR codes")
        .description(
            "Composes an A4 invoice from lines, discount and tax, checks the total to the last digit, and renders it to PDF in a browser. \
             Each payment method becomes a wallet URI (EIP-681, Solana Pay, BIP-21 or TON) and a QR code on the page. \
             The response also lists the URIs, so a payment page can use them.",
        )
        .errors(&[
            &crate::errors::INVALID_DOCUMENT,
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.invoice.render.v1.json"))
        .handler_async(render)
}
