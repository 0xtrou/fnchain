//! `multi.receipt.render`: a transaction's data to a PDF receipt and a balanced journal entry.
//! The caller sends what happened on chain and the fiat rate; the API reads no chain and no prices.

use super::layout::{self, Cell, Col, Doc, INK, MUTED, MX};
use super::{Dec, PdfFile, dec, invalid, opt_text, pdf_file, right_edge, text};
use crate::num::Num;
use crate::time;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Api, Ctx};
use snapfzz_shared_render::brand;
use snapfzz_shared_render::fmt::short;
use snapfzz_shared_render::svg::Text;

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

pub fn compose(i: &ReceiptIn, white_label: bool) -> Result<(Vec<String>, ReceiptOut), ApiError> {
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
    let mut facts: Vec<(String, Cell)> = vec![
        ("Status".into(), Cell::new("Confirmed").bold()),
        ("Network".into(), Cell::new(chain)),
        ("Time".into(), Cell::new(time::date_time_utc(i.timestamp))),
    ];
    if let Some(b) = i.block {
        facts.push(("Block".into(), Cell::new(b.to_string()).mono()));
    }
    facts.push(("Transaction".into(), Cell::new(hash.clone()).mono()));
    facts.push(("From".into(), Cell::new(from).mono()));
    facts.push(("To".into(), Cell::new(to).mono()));
    facts.push((
        "Amount".into(),
        Cell::new(format!("{} {asset}", paid.grouped()))
            .mono()
            .bold(),
    ));
    if let Some((f, fa, _)) = &fee {
        facts.push((
            "Network fee".into(),
            Cell::new(format!("{} {fa}", f.grouped())).mono(),
        ));
    }
    if i.fiat.is_some() {
        facts.push((
            "Value".into(),
            Cell::new(format!("{} {currency}", main.grouped()))
                .mono()
                .bold(),
        ));
    }
    if let Some(e) = opt_text("entity", &i.entity, 80, 1)? {
        facts.push(("Entity".into(), Cell::new(e)));
    }
    if let Some(m) = opt_text("memo", &i.memo, 200, 1)? {
        facts.push(("Memo".into(), Cell::new(m)));
    }
    let brand = opt_text("brand_name", &i.brand_name, 24, 1)?;

    let mut d = Doc::new(white_label, brand);
    d.title("Receipt");
    let right = right_edge();
    d.text(
        right,
        64.0,
        &short(&hash, 10, 8),
        Text::new(10.0, 500, INK).mono().end(),
    );
    d.text(
        right,
        80.0,
        &time::date_long(i.timestamp),
        Text::new(9.5, 400, MUTED).end(),
    );
    d.y = 124.0;
    layout::facts(&mut d, facts);

    d.y += 28.0;
    d.ensure(110.0);
    d.label(MX, d.y, &format!("Journal entry ({currency})"));
    d.y += 12.0;
    let cols = [
        Col {
            x: MX,
            width: 290.0,
            right: false,
            label: "Account".into(),
        },
        Col {
            x: 350.0,
            width: 90.0,
            right: true,
            label: "Debit".into(),
        },
        Col {
            x: 450.0,
            width: right - 450.0,
            right: true,
            label: "Credit".into(),
        },
    ];
    let cell = |v: &str| {
        Cell::new(if v.is_empty() {
            String::new()
        } else {
            Dec::parse(v).map(Dec::grouped).unwrap_or_default()
        })
        .mono()
    };
    let rows = journal
        .iter()
        .map(|l| {
            vec![
                Cell::new(l.account.clone()),
                cell(&l.debit),
                cell(&l.credit),
            ]
        })
        .collect();
    layout::table(&mut d, &cols, rows);
    let out = ReceiptOut {
        file: PdfFile {
            content_type: String::new(),
            encoding: String::new(),
            bytes: 0,
            pages: 0,
            sha256: String::new(),
            disclaimer: String::new(),
            data: String::new(),
        },
        currency,
        journal,
    };
    Ok((d.finish(), out))
}

async fn render(i: ReceiptIn, ctx: Ctx) -> Result<ReceiptOut, ApiError> {
    let (pages, mut out) = compose(&i, ctx.white_label)?;
    out.file = pdf_file(&pages, "Receipt", brand::DISCLAIMER)?;
    Ok(out)
}

pub fn render_v1() -> Api {
    Api::builder::<ReceiptIn, ReceiptOut>("multi.receipt.render", "1.0.0")
        .summary("Transaction data to a PDF receipt and a journal entry")
        .description(
            "Lays out a receipt for one confirmed transfer, returns it as a PDF built in the Worker, and returns a balanced journal entry: debits equal credits to the last digit. \
             You send what happened on chain and, for a fiat entry, the rate; the API reads no chain and no prices. The same input gives the same PDF bytes. For analytics, research and educational use only; not for legal, tax or accounting use.",
        )
        .errors(&[
            &crate::errors::INVALID_DOCUMENT,
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.receipt.render.v1.json"))
        .handler_async(render)
}
