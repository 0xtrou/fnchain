//! `multi.statement.render`: assets and transactions to a monthly statement PDF. A job
//! (`POST /v1/statement/render (job)`): up to 500 entries make several pages, so the call answers 202
//! and the PDF is the result file. It reads no chain and no prices; the caller sends both.

use super::layout::{self, Cell, Col, Doc, INK, MX};
use super::{COL2, Dec, Party, dec, invalid, party, pdf_bytes, right_edge, text};
use crate::num::Num;
use crate::time;
use fnchain_shared_core::ApiError;
use fnchain_shared_engine::{Api, Ctx, JobIo, JobPlan};
use fnchain_shared_render::svg::Text;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::rc::Rc;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Holding {
    pub asset: String,
    /// Quantity at the end of the period, a decimal string.
    pub quantity: Num,
    /// Price of one unit in the statement currency at the end of the period.
    pub price: Num,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// Time, Unix milliseconds.
    pub time: i64,
    /// `Received`, `Sent`, `Swap` and so on, at most 24 characters.
    pub kind: String,
    pub asset: String,
    /// Signed quantity: negative when the asset left.
    pub quantity: Num,
    /// Value in the statement currency at the time, signed like the quantity.
    pub value: Num,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StatementIn {
    /// Period, such as `November 2026`.
    pub period: String,
    pub owner: Party,
    /// Currency code of every value, at most 8 characters.
    pub currency: String,
    pub holdings: Vec<Holding>,
    pub entries: Vec<Entry>,
    pub brand_name: Option<String>,
}

/// The statement pages and the closing value of all holdings.
pub fn compose(i: &StatementIn, white_label: bool) -> Result<(Vec<String>, Dec), ApiError> {
    if i.holdings.is_empty() || i.holdings.len() > 200 || i.entries.len() > 500 {
        return Err(invalid(
            "holdings",
            "A statement has 1 to 200 holdings and up to 500 entries.",
        ));
    }
    let currency = text("currency", &i.currency, 8, 1)?;
    let big = || invalid("holdings", "The amounts are too large to add up.");
    let mut total = Dec::ZERO;
    let mut holdings: Vec<Vec<Cell>> = Vec::new();
    for h in &i.holdings {
        let (q, p) = (dec("quantity", &h.quantity)?, dec("price", &h.price)?);
        let v = q.times(p).and_then(|v| v.round(2)).ok_or_else(big)?;
        total = total.plus(v).ok_or_else(big)?;
        holdings.push(vec![
            Cell::new(text("asset", &h.asset, 12, 1)?).bold(),
            Cell::new(q.grouped()).mono(),
            Cell::new(p.grouped()).mono(),
            Cell::new(v.grouped()).mono(),
        ]);
    }
    let mut entries: Vec<Vec<Cell>> = Vec::new();
    for e in &i.entries {
        let (q, v) = (dec("quantity", &e.quantity)?, dec("value", &e.value)?);
        let color = if v.is_negative() {
            "#B91C1C"
        } else {
            "#15803D"
        };
        entries.push(vec![
            Cell::new(time::date_long(e.time)),
            Cell::new(text("kind", &e.kind, 24, 1)?),
            Cell::new(text("asset", &e.asset, 12, 1)?),
            Cell::new(q.grouped()).mono().color(color),
            Cell::new(v.round(2).ok_or_else(big)?.grouped())
                .mono()
                .color(color),
        ]);
    }
    let period = text("period", &i.period, 40, 1)?;
    let brand = i
        .brand_name
        .as_deref()
        .map(|b| text("brand_name", b, 24, 1))
        .transpose()?;

    let mut d = Doc::new(white_label, brand);
    d.title("Statement");
    let right = right_edge();
    d.text(right, 64.0, &period, Text::new(10.0, 600, INK).end());
    d.y = 128.0;
    d.label(MX, d.y, "Account holder");
    d.label(COL2, d.y, "Closing value");
    d.y += 12.0;
    let used = party(&mut d, MX, COL2 - MX - 16.0, &i.owner)?;
    d.text(
        COL2,
        d.y + 14.0,
        &format!("{} {currency}", total.grouped()),
        Text::new(14.0, 500, INK).mono(),
    );
    d.y += used.max(30.0) + 26.0;

    d.label(MX, d.y, "Holdings");
    d.y += 10.0;
    let cols = [
        Col {
            x: MX,
            width: 120.0,
            right: false,
            label: "Asset".into(),
        },
        Col {
            x: 180.0,
            width: 120.0,
            right: true,
            label: "Quantity".into(),
        },
        Col {
            x: 310.0,
            width: 110.0,
            right: true,
            label: "Price".into(),
        },
        Col {
            x: 430.0,
            width: right - 430.0,
            right: true,
            label: format!("Value ({currency})"),
        },
    ];
    layout::table(&mut d, &cols, holdings);
    if !entries.is_empty() {
        d.y += 26.0;
        d.ensure(80.0);
        d.label(MX, d.y, "Activity");
        d.y += 10.0;
        let cols = [
            Col {
                x: MX,
                width: 100.0,
                right: false,
                label: "Date".into(),
            },
            Col {
                x: 156.0,
                width: 90.0,
                right: false,
                label: "Type".into(),
            },
            Col {
                x: 256.0,
                width: 60.0,
                right: false,
                label: "Asset".into(),
            },
            Col {
                x: 326.0,
                width: 100.0,
                right: true,
                label: "Quantity".into(),
            },
            Col {
                x: 436.0,
                width: right - 436.0,
                right: true,
                label: format!("Value ({currency})"),
            },
        ];
        layout::table(&mut d, &cols, entries);
    }
    Ok((d.finish(), total))
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StatementOut {
    /// Closing value of all holdings, in the statement currency.
    pub closing_value: String,
    pub currency: String,
    /// Number of A4 pages.
    pub pages: u32,
    /// Size of the result file in bytes.
    pub bytes: u32,
    /// SHA-256 of the PDF, hex. The same input gives the same bytes.
    pub sha256: String,
    /// The result file is a PDF.
    pub result_format: String,
    /// The use this document is for. The same text is printed on every page.
    pub disclaimer: String,
    pub summary: String,
}

fn validate(i: &StatementIn) -> Result<JobPlan, ApiError> {
    compose(i, false)?;
    Ok(JobPlan {
        units: (i.holdings.len() + i.entries.len()) as i64,
        uploads: Vec::new(),
    })
}

async fn run(i: StatementIn, ctx: Ctx, io: Rc<dyn JobIo>) -> Result<StatementOut, ApiError> {
    let (pages, total) = compose(&i, ctx.white_label)?;
    io.progress(40).await;
    let pdf = pdf_bytes(&pages, &format!("Statement {}", i.period.trim()))?;
    let mut out = io.create_output("application/pdf", "pdf").await?;
    out.write(&pdf).await?;
    out.finish(pages.len() as u64).await?;
    let closing_value = total.text();
    Ok(StatementOut {
        summary: format!(
            "Statement for {}: closing value {} {}, {} pages.",
            i.period.trim(),
            total.grouped(),
            i.currency.trim(),
            pages.len()
        ),
        closing_value,
        currency: i.currency.trim().to_string(),
        pages: pages.len() as u32,
        bytes: pdf.len() as u32,
        sha256: hex::encode(Sha256::digest(&pdf)),
        result_format: "pdf".into(),
        disclaimer: fnchain_shared_render::brand::DISCLAIMER.to_string(),
    })
}

pub fn render_v1() -> Api {
    Api::builder::<StatementIn, StatementOut>("multi.statement.render", "1.0.0")
        .summary("Assets and transactions to a monthly statement PDF")
        .description(
            "Lays out an A4 statement: account holder, closing value, holdings and up to 500 activity lines over as many pages as needed, with the header repeated on each page. \
             You send quantities, prices and entries; the API reads no chain and no prices. Runs as a job: the call answers 202 with a job id, and the PDF is downloaded when the job has succeeded. The same input gives the same PDF bytes. For analytics, research and educational use only; not for legal, tax or accounting use.",
        )
        .errors(&[
            &crate::errors::INVALID_DOCUMENT,
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.statement.render.v1.json"))
        .job(validate, run)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> StatementIn {
        serde_json::from_value(serde_json::json!({
            "period": "November 2026",
            "owner": { "name": "Acme Ltd" },
            "currency": "USD",
            "holdings": [
                { "asset": "ETH", "quantity": "1.5", "price": "1665.50" },
                { "asset": "USDC", "quantity": "2500", "price": "1" }
            ],
            "entries": [
                { "time": 1796083200000i64, "kind": "Received", "asset": "USDC", "quantity": "2500", "value": "2500" },
                { "time": 1796169600000i64, "kind": "Sent", "asset": "ETH", "quantity": "-0.25", "value": "-416.38" }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn closing_value_is_exact_and_pages_are_stable() {
        let (pages, total) = compose(&input(), false).unwrap();
        assert_eq!(total.text(), "4998.25");
        assert!(pages[0].contains("4,998.25 USD") && pages[0].contains("#B91C1C"));
        assert_eq!(pages, compose(&input(), false).unwrap().0);
    }

    #[test]
    fn five_hundred_entries_run_over_several_pages_and_make_a_pdf() {
        let mut i = input();
        i.entries = (0..500)
            .map(|n| Entry {
                time: 1796083200000 + n * 86_400_000,
                kind: "Received".into(),
                asset: "USDC".into(),
                quantity: crate::num::Num::Text("10".into()),
                value: crate::num::Num::Text("10".into()),
            })
            .collect();
        let (pages, _) = compose(&i, false).unwrap();
        assert!(pages.len() >= 8, "{}", pages.len());
        let pdf = super::super::pdf_file(&pages, "Statement", "n").unwrap();
        assert_eq!(pdf.pages as usize, pages.len());
    }

    #[test]
    fn no_holdings_is_refused() {
        let mut i = input();
        i.holdings.clear();
        assert!(compose(&i, false).is_err());
    }
}
