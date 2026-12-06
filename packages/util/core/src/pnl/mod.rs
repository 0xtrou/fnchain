//! `multi.card.pnl`: trade data to a PnL share card.

mod draw;

use crate::chart::Theme;
use crate::errors::{INVALID_DECIMAL, INVALID_OPTION};
use crate::num::{Num, percent_2dp, scaled};
use crate::opts;
use schemars::JsonSchema;
use serde::Deserialize;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Api, Ctx};
use snapfzz_shared_render::{Format, ImageOut};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Long,
    Short,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PnlIn {
    /// Pair shown in the header, such as `SOL/USDC`. At most 24 characters.
    pub symbol: String,
    /// Small label after the pair, such as `Perp` or `Spot`. At most 12 characters.
    pub market: Option<String>,
    /// `long` (default) or `short`.
    pub side: Option<Side>,
    /// Leverage from 1 to 1,000. Shown as `5x` and used to compute the return when `roi_percent` is not sent.
    pub leverage: Option<u32>,
    /// Entry price, a decimal string.
    pub entry_price: Num,
    /// Exit (or mark) price, a decimal string.
    pub exit_price: Num,
    /// Realized PnL in the quote currency, a signed decimal string such as `"12840.55"`.
    pub pnl: Num,
    /// Quote currency shown after the PnL, such as `USDC`. At most 10 characters.
    pub quote: Option<String>,
    /// Position size in the quote currency, a decimal string.
    pub size: Option<Num>,
    /// Return to show, in percent, such as `"128.40"`. Default: computed from the prices and leverage.
    pub roi_percent: Option<Num>,
    /// Open time, Unix milliseconds. Used for the price-path axis.
    pub opened_at: Option<i64>,
    /// Close time, Unix milliseconds. Shown in the footer.
    pub closed_at: Option<i64>,
    /// Price samples from open to close, 2 to 300, oldest first. Draws the price path.
    pub path: Option<Vec<Num>>,
    /// Handle shown top right, such as `@trader`. At most 24 characters.
    pub handle: Option<String>,
    /// `dark` (default) or `light`.
    pub theme: Option<Theme>,
    /// `png` (default) or `svg`.
    pub format: Option<Format>,
    /// Pixels per unit, 1 or 2. Default 1.
    pub scale: Option<u32>,
    /// Footer text for accounts with the white-label perk. Ignored for others.
    pub brand_name: Option<String>,
}

#[derive(Clone)]
pub(crate) struct Card {
    pub symbol: String,
    pub market: Option<String>,
    pub side: Side,
    pub leverage: Option<u32>,
    pub entry: String,
    pub exit: String,
    pub pnl: String,
    pub quote: String,
    pub size: Option<String>,
    pub roi: String,
    pub positive: bool,
    pub opened_at: Option<i64>,
    pub closed_at: Option<i64>,
    pub path: Vec<f64>,
    pub handle: Option<String>,
    pub dark: bool,
    pub white_label: bool,
    pub brand: Option<String>,
}

fn zero(text: &str) -> bool {
    text.trim_start_matches(['+', '-'])
        .chars()
        .all(|c| c == '0' || c == '.')
}

async fn render(i: PnlIn, ctx: Ctx) -> Result<ImageOut, ApiError> {
    let o = opts::opts(i.format, i.scale, Format::Png)?;
    let entry = i.entry_price.text("entry_price")?;
    let exit = i.exit_price.text("exit_price")?;
    let pnl = i.pnl.text("pnl")?;
    let size = i.size.as_ref().map(|s| s.text("size")).transpose()?;
    if let Some(l) = i.leverage
        && !(1..=1000).contains(&l)
    {
        return Err(opts::invalid("leverage", "leverage must be 1 to 1,000."));
    }
    let side = i.side.unwrap_or_default();
    let roi = match &i.roi_percent {
        Some(r) => {
            let t = r.text("roi_percent")?;
            scaled(&t).ok_or_else(|| crate::num::bad("roi_percent"))?;
            t
        }
        None => {
            let (e, x) = (scaled(&entry), scaled(&exit));
            let (Some(e), Some(x)) = (e, x) else {
                return Err(crate::num::bad("entry_price"));
            };
            if e <= 0 {
                return Err(ApiError::new(
                    &INVALID_DECIMAL,
                    "entry_price must be above zero to compute the return.",
                )
                .with_field("entry_price"));
            }
            let diff = if side == Side::Long { x - e } else { e - x };
            let lev = i128::from(i.leverage.unwrap_or(1));
            percent_2dp(diff * lev, e).ok_or_else(|| crate::num::bad("entry_price"))?
        }
    };
    let path = match &i.path {
        Some(p) => {
            if !(2..=300).contains(&p.len()) {
                return Err(
                    ApiError::new(&INVALID_OPTION, "path takes 2 to 300 price samples.")
                        .with_field("path"),
                );
            }
            p.iter()
                .map(|n| n.f64("path"))
                .collect::<Result<Vec<_>, _>>()?
        }
        None => Vec::new(),
    };
    let positive = if zero(&pnl) {
        !roi.starts_with('-')
    } else {
        !pnl.starts_with('-')
    };
    let card = Card {
        symbol: opts::text("symbol", &i.symbol, 24)?,
        market: i
            .market
            .as_deref()
            .map(|m| opts::text("market", m, 12))
            .transpose()?,
        side,
        leverage: i.leverage,
        entry,
        exit,
        pnl,
        quote: opts::text("quote", i.quote.as_deref().unwrap_or(""), 10)?,
        size,
        roi,
        positive,
        opened_at: i.opened_at,
        closed_at: i.closed_at,
        path,
        handle: i
            .handle
            .as_deref()
            .map(|h| opts::text("handle", h, 24))
            .transpose()?,
        dark: i.theme.unwrap_or_default() == Theme::Dark,
        white_label: ctx.white_label,
        brand: i
            .brand_name
            .as_deref()
            .map(|b| opts::text("brand_name", b, 24))
            .transpose()?,
    };
    let (svg, alt) = draw::draw(&card);
    opts::finish(svg, draw::W, draw::H, o, alt)
}

pub fn card_v1() -> Api {
    Api::builder::<PnlIn, ImageOut>("multi.card.pnl", "1.0.0")
        .summary("Trade data to a PnL share card")
        .description(
            "Draws a 1200 by 630 card with the return, realized PnL, entry and exit prices, size and an optional price path, dark or light, as PNG or SVG. \
             The return is computed from the prices and leverage unless you send `roi_percent`. Accounts with the white-label perk get no Snapfzz branding; the notice stays. The card is for analytics, research and educational use only, not for legal, tax or accounting use.",
        )
        .errors(&[
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::INVALID_OPTION,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.card.pnl.v1.json"))
        .handler_async(render)
}
