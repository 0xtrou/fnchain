//! `multi.statement.render`, composition only: assets and transactions to a monthly statement page.
//! The catalog lists this API as a job (`POST /v1/statement/render (job)`), so it is not in the engine
//! until the jobs domain can run it; the page below is what that job will send to the browser.

use super::{Dec, Party, dec, invalid, page, party_html, text};
use crate::num::Num;
use crate::time;
use schemars::JsonSchema;
use serde::Deserialize;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_render::svg::esc;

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

/// The statement page and the closing value of all holdings.
pub fn compose(i: &StatementIn, white_label: bool) -> Result<(String, Dec), ApiError> {
    if i.holdings.is_empty() || i.holdings.len() > 200 || i.entries.len() > 500 {
        return Err(invalid(
            "holdings",
            "A statement has 1 to 200 holdings and up to 500 entries.",
        ));
    }
    let currency = text("currency", &i.currency, 8, 1)?;
    let big = || invalid("holdings", "The amounts are too large to add up.");
    let mut total = Dec::ZERO;
    let mut rows = String::new();
    for h in &i.holdings {
        let (q, p) = (dec("quantity", &h.quantity)?, dec("price", &h.price)?);
        let v = q.times(p).and_then(|v| v.round(2)).ok_or_else(big)?;
        total = total.plus(v).ok_or_else(big)?;
        rows.push_str(&format!(
            "<tr><td>{}</td><td class=\"r num\">{}</td><td class=\"r num\">{}</td><td class=\"r num\">{}</td></tr>",
            esc(&text("asset", &h.asset, 12, 1)?),
            q.grouped(),
            p.grouped(),
            v.grouped()
        ));
    }
    let mut entries = String::new();
    for e in &i.entries {
        let (q, v) = (dec("quantity", &e.quantity)?, dec("value", &e.value)?);
        let class = if v.is_negative() { "neg" } else { "pos" };
        entries.push_str(&format!(
            "<tr><td class=\"num\">{}</td><td>{}</td><td>{}</td><td class=\"r num {class}\">{}</td><td class=\"r num {class}\">{}</td></tr>",
            time::date_long(e.time),
            esc(&text("kind", &e.kind, 24, 1)?),
            esc(&text("asset", &e.asset, 12, 1)?),
            q.grouped(),
            v.round(2).ok_or_else(big)?.grouped()
        ));
    }
    let period = text("period", &i.period, 40, 1)?;
    let entries_html = if entries.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"label\" style=\"margin-top:26px\">Activity</div><table><thead><tr><th>Date</th><th>Type</th><th>Asset</th><th class=\"r\">Quantity</th><th class=\"r\">Value ({})</th></tr></thead><tbody>{entries}</tbody></table>",
            esc(&currency)
        )
    };
    let body = format!(
        "<div class=\"head\"><div><div class=\"bar\"></div><h1>Statement</h1></div><div class=\"meta\"><div><b>{}</b></div></div></div>\
         <div class=\"cols\"><div class=\"col\"><div class=\"label\">Account holder</div>{}</div><div class=\"col\"><div class=\"label\">Closing value</div><div class=\"name num\">{} {}</div></div></div>\
         <div class=\"label\">Holdings</div><table><thead><tr><th>Asset</th><th class=\"r\">Quantity</th><th class=\"r\">Price</th><th class=\"r\">Value ({})</th></tr></thead><tbody>{rows}</tbody></table>{entries_html}",
        esc(&period),
        party_html(&i.owner)?,
        total.grouped(),
        esc(&currency),
        esc(&currency)
    );
    let brand = i
        .brand_name
        .as_deref()
        .map(|b| text("brand_name", b, 24, 1))
        .transpose()?;
    Ok((
        page(
            &format!("Statement {period}"),
            &body,
            white_label,
            brand.as_deref(),
        ),
        total,
    ))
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
    fn closing_value_is_exact_and_page_is_stable() {
        let (html, total) = compose(&input(), false).unwrap();
        assert_eq!(total.text(), "4998.25");
        assert!(html.contains("4,998.25 USD") && html.contains("class=\"r num neg\""));
        assert_eq!(html, compose(&input(), false).unwrap().0);
    }

    #[test]
    fn no_holdings_is_refused() {
        let mut i = input();
        i.holdings.clear();
        assert!(compose(&i, false).is_err());
    }
}
