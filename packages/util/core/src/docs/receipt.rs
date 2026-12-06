//! `multi.receipt.render`: a transaction's data to a PDF receipt and a balanced journal entry.
//! The caller sends what happened on chain and the fiat rate; the API reads no chain and no prices.

use super::{Dec, PdfFile, dec, invalid, opt_text, page, pdf_file, text};
use crate::num::Num;
use crate::time;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Api, Ctx};
use snapfzz_shared_render::fmt::short;
use snapfzz_shared_render::svg::esc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    /// The entity paid (default).
    #[default]
    Out,
    /// The entity received.
    In,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fee {
    /// Fee in the smallest unit of its asset, an integer string.
    pub amount: String,
    /// Fee asset, such as `ETH`. At most 12 characters.
    pub asset: String,
    /// Decimals of the fee asset, 0 to 18.
    pub decimals: u8,
    /// Fiat per 1 unit of the fee asset. Needed when `fiat` is set and the fee asset differs from the paid asset.
    pub rate: Option<Num>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fiat {
    /// Currency code, at most 8 characters.
    pub currency: String,
    /// Fiat per 1 unit of the paid asset at the time of the transaction.
    pub rate: Num,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Accounts {
    /// Account that holds the asset. Default `Digital assets`.
    pub asset: Option<String>,
    /// The other side. Default `Accounts payable` for `out` and `Accounts receivable` for `in`.
    pub counter: Option<String>,
    /// Account for the network fee. Default `Network fees`.
    pub fee: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReceiptIn {
    /// Chain name shown on the receipt, such as `Ethereum`. At most 24 characters.
    pub chain: String,
    /// Transaction hash or signature, at most 100 characters.
    pub hash: String,
    /// Block time, Unix milliseconds.
    pub timestamp: i64,
    /// Block number or slot.
    pub block: Option<u64>,
    pub from: String,
    pub to: String,
    /// Paid asset symbol, at most 12 characters.
    pub asset: String,
    /// Amount in the smallest unit, an integer string.
    pub amount: String,
    /// Decimals of the paid asset, 0 to 18.
    pub decimals: u8,
    pub fee: Option<Fee>,
    /// `out` (default) or `in`.
    pub direction: Option<Direction>,
    /// Values the entry in fiat. Without it the entry is in the paid asset.
    pub fiat: Option<Fiat>,
    /// Who the receipt is for, at most 80 characters.
    pub entity: Option<String>,
    /// Note, at most 200 characters.
    pub memo: Option<String>,
    pub accounts: Option<Accounts>,
    /// Footer text for accounts with the white-label perk. Ignored for others.
    pub brand_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct JournalLine {
    pub account: String,
    /// Decimal string, empty when the line is a credit.
    pub debit: String,
    /// Decimal string, empty when the line is a debit.
    pub credit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReceiptOut {
    pub file: PdfFile,
    /// Currency of the journal lines: the fiat currency, or the paid asset.
    pub currency: String,
    /// Balanced lines: the debits equal the credits to the last digit.
    pub journal: Vec<JournalLine>,
}

fn units(field: &str, amount: &str, decimals: u8) -> Result<Dec, ApiError> {
    if decimals > 18 {
        return Err(invalid(field, "decimals must be 0 to 18."));
    }
    Dec::from_units(amount, u32::from(decimals))
        .filter(|d| d.m > 0)
        .ok_or_else(|| {
            invalid(
                field,
                format!("{field} must be a positive integer in the smallest unit."),
            )
        })
}

fn big() -> ApiError {
    invalid("amount", "The amounts are too large to value.")
}

pub fn compose(i: &ReceiptIn, white_label: bool) -> Result<(String, ReceiptOut), ApiError> {
    let asset = text("asset", &i.asset, 12, 1)?;
    let paid = units("amount", &i.amount, i.decimals)?;
    let direction = i.direction.unwrap_or_default();
    let fee = match &i.fee {
        Some(f) => Some((
            units("fee.amount", &f.amount, f.decimals)?,
            text("fee.asset", &f.asset, 12, 1)?,
            f,
        )),
        None => None,
    };
    let (currency, dp, rate, fee_rate): (String, u32, Option<Dec>, Option<Dec>) = match &i.fiat {
        Some(f) => {
            let rate = dec("fiat.rate", &f.rate)?;
            let fee_rate = match &fee {
                Some((_, fa, ff)) => match &ff.rate {
                    Some(r) => Some(dec("fee.rate", r)?),
                    None if *fa == asset => Some(rate),
                    None => {
                        return Err(invalid(
                            "fee.rate",
                            "fee.rate is needed when the fee asset differs from the paid asset.",
                        ));
                    }
                },
                None => None,
            };
            (
                text("fiat.currency", &f.currency, 8, 1)?,
                2,
                Some(rate),
                fee_rate,
            )
        }
        None => (asset.clone(), u32::from(i.decimals), None, None),
    };
    let value = |d: Dec, r: Option<Dec>| -> Result<Dec, ApiError> {
        match r {
            Some(r) => d.times(r).and_then(|v| v.round(dp)).ok_or_else(big),
            None => d.round(dp).ok_or_else(big),
        }
    };
    let main = value(paid, rate)?;
    let fee_value = match &fee {
        Some((f, fa, _)) if i.fiat.is_some() || *fa == asset => Some(value(*f, fee_rate)?),
        Some(_) => None,
        None => None,
    };
    let acc = i.accounts.clone().unwrap_or(Accounts {
        asset: None,
        counter: None,
        fee: None,
    });
    let asset_acct =
        opt_text("accounts.asset", &acc.asset, 60, 1)?.unwrap_or_else(|| "Digital assets".into());
    let counter_acct = opt_text("accounts.counter", &acc.counter, 60, 1)?.unwrap_or_else(|| {
        if direction == Direction::Out {
            "Accounts payable".into()
        } else {
            "Accounts receivable".into()
        }
    });
    let fee_acct =
        opt_text("accounts.fee", &acc.fee, 60, 1)?.unwrap_or_else(|| "Network fees".into());
    let line = |account: &str, debit: Option<Dec>, credit: Option<Dec>| JournalLine {
        account: account.to_string(),
        debit: debit.map(Dec::text).unwrap_or_default(),
        credit: credit.map(Dec::text).unwrap_or_default(),
    };
    let mut journal = Vec::new();
    match direction {
        Direction::Out => {
            let fee_part = fee_value.unwrap_or(Dec::ZERO);
            journal.push(line(&counter_acct, Some(main), None));
            if fee_value.is_some() {
                journal.push(line(&fee_acct, Some(fee_part), None));
            }
            journal.push(line(
                &asset_acct,
                None,
                Some(main.plus(fee_part).ok_or_else(big)?),
            ));
        }
        Direction::In => {
            journal.push(line(&asset_acct, Some(main), None));
            journal.push(line(&counter_acct, None, Some(main)));
        }
    }

    let chain = text("chain", &i.chain, 24, 1)?;
    let hash = text("hash", &i.hash, 100, 1)?;
    let (from, to) = (text("from", &i.from, 100, 1)?, text("to", &i.to, 100, 1)?);
    let mut facts = String::new();
    let mut fact = |k: &str, v: String| {
        facts.push_str(&format!(
            "<tr><td class=\"muted\" style=\"width:32%\">{k}</td><td>{v}</td></tr>"
        ))
    };
    fact("Status", "<span class=\"pill\">Confirmed</span>".into());
    fact("Network", esc(&chain));
    fact("Time", time::date_time_utc(i.timestamp));
    if let Some(b) = i.block {
        fact("Block", format!("<span class=\"num\">{b}</span>"));
    }
    fact(
        "From",
        format!("<span class=\"mono\">{}</span>", esc(&from)),
    );
    fact("To", format!("<span class=\"mono\">{}</span>", esc(&to)));
    fact(
        "Amount",
        format!("<b class=\"num\">{} {}</b>", paid.grouped(), esc(&asset)),
    );
    if let Some((f, fa, _)) = &fee {
        fact(
            "Network fee",
            format!("<span class=\"num\">{} {}</span>", f.grouped(), esc(fa)),
        );
    }
    if i.fiat.is_some() {
        fact(
            "Value",
            format!("<b class=\"num\">{} {}</b>", main.grouped(), esc(&currency)),
        );
    }
    if let Some(e) = opt_text("entity", &i.entity, 80, 1)? {
        fact("Entity", esc(&e));
    }
    if let Some(m) = opt_text("memo", &i.memo, 200, 1)? {
        fact("Memo", esc(&m));
    }
    let mut rows = String::new();
    for l in &journal {
        let cell = |v: &str| {
            if v.is_empty() {
                String::new()
            } else {
                Dec::parse(v).map(Dec::grouped).unwrap_or_default()
            }
        };
        rows.push_str(&format!(
            "<tr><td>{}</td><td class=\"r num\">{}</td><td class=\"r num\">{}</td></tr>",
            esc(&l.account),
            cell(&l.debit),
            cell(&l.credit)
        ));
    }
    let body = format!(
        "<div class=\"head\"><div><div class=\"bar\"></div><h1>Receipt</h1></div><div class=\"meta\"><div class=\"mono\"><b>{}</b></div><div>{}</div></div></div>\
         <table><tbody>{facts}</tbody></table>\
         <div class=\"label\" style=\"margin-top:26px\">Journal entry ({})</div>\
         <table><thead><tr><th>Account</th><th class=\"r\">Debit</th><th class=\"r\">Credit</th></tr></thead><tbody>{rows}</tbody></table>",
        esc(&short(&hash, 10, 8)),
        time::date_long(i.timestamp),
        esc(&currency)
    );
    let brand = opt_text("brand_name", &i.brand_name, 24, 1)?;
    let html = page("Receipt", &body, white_label, brand.as_deref());
    Ok((
        html,
        ReceiptOut {
            file: pdf_file(&[], ""),
            currency,
            journal,
        },
    ))
}

async fn render(i: ReceiptIn, ctx: Ctx) -> Result<ReceiptOut, ApiError> {
    let (html, mut out) = compose(&i, ctx.white_label)?;
    let pdf = ctx.pdf(html.clone()).await?;
    out.file = pdf_file(&pdf, &html);
    Ok(out)
}

pub fn render_v1() -> Api {
    Api::builder::<ReceiptIn, ReceiptOut>("multi.receipt.render", "1.0.0")
        .summary("Transaction data to a PDF receipt and a journal entry")
        .description(
            "Renders a receipt for one confirmed transfer and returns a balanced journal entry: debits equal credits to the last digit. \
             You send what happened on chain and, for a fiat entry, the rate; the API reads no chain and no prices.",
        )
        .errors(&[
            &crate::errors::INVALID_DOCUMENT,
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.receipt.render.v1.json"))
        .handler_async(render)
}
