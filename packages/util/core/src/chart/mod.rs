//! `multi.chart.render`: OHLCV candles to a candlestick chart in the Binance look.
//! The candles come from the caller (Binance klines, CoinGecko OHLC or objects),
//! so the API stays a pure function of its input.

mod draw;
mod indicators;

use crate::errors::{INVALID_CANDLES, INVALID_DECIMAL, INVALID_OPTION};
use crate::num::Num;
use crate::opts;
use schemars::JsonSchema;
use serde::Deserialize;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Api, Ctx};
use snapfzz_shared_render::{Format, ImageOut};

pub const MAX_CANDLES: usize = 1000;

/// One candle: a Binance kline row, a CoinGecko OHLC row, or an object.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Candle {
    /// `[openTime, open, high, low, close, volume?, ...]`. Anything after the volume is ignored.
    Row(Vec<Num>),
    Obj(CandleObj),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CandleObj {
    /// Open time in Unix milliseconds.
    pub t: i64,
    pub o: Num,
    pub h: Num,
    pub l: Num,
    pub c: Num,
    /// Volume in base units. Leave it out to draw no volume bars.
    pub v: Option<Num>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChartIn {
    /// 2 to 1,000 candles, oldest first.
    pub candles: Vec<Candle>,
    /// Shown top left, such as `BTC/USDT`. At most 24 characters.
    pub symbol: String,
    /// Shown next to the symbol, such as `1h`. At most 8 characters.
    pub interval: Option<String>,
    /// `dark` (default) or `light`.
    pub theme: Option<Theme>,
    /// Image width, 480 to 2,000. Default 1200.
    pub width: Option<u32>,
    /// Image height, 320 to 1,200. Default 675.
    pub height: Option<u32>,
    /// Decimals on prices. Default: chosen from the price level.
    pub price_decimals: Option<u8>,
    /// Simple moving average periods, up to 4, each 2 to 500. Default `[7, 25, 99]`; `[]` draws none.
    pub sma: Option<Vec<u32>>,
    /// Exponential moving average periods, up to 4, each 2 to 500. Default none.
    pub ema: Option<Vec<u32>>,
    /// Draw Bollinger bands (20, 2). Default false.
    pub bollinger: Option<bool>,
    /// Draw the volume pane when candles carry volume. Default true.
    pub volume: Option<bool>,
    /// `png` (default) or `svg`.
    pub format: Option<Format>,
    /// Pixels per unit, 1 or 2. Default 1.
    pub scale: Option<u32>,
    /// Footer text for accounts with the white-label perk. Ignored for others.
    pub brand_name: Option<String>,
}

/// A validated candle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct C {
    pub t: i64,
    pub o: f64,
    pub h: f64,
    pub l: f64,
    pub c: f64,
    pub v: Option<f64>,
}

fn invalid(msg: impl Into<String>) -> ApiError {
    ApiError::new(&INVALID_CANDLES, msg).with_field("candles")
}

fn time(n: &Num) -> Option<i64> {
    match n {
        Num::Int(i) => Some(*i),
        Num::Text(s) => s.trim().parse().ok(),
        Num::Float(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => Some(*f as i64),
        Num::Float(_) => None,
    }
}

fn price(n: &Num, i: usize, name: &str) -> Result<f64, ApiError> {
    let v = n.f64(name).map_err(|_| {
        ApiError::new(
            &INVALID_DECIMAL,
            format!("candle {i}: {name} must be a plain decimal."),
        )
        .with_field("candles")
    })?;
    if v < 0.0 {
        return Err(invalid(format!("candle {i}: {name} is negative.")));
    }
    Ok(v)
}

pub(crate) fn parse(cs: &[Candle]) -> Result<Vec<C>, ApiError> {
    if cs.len() < 2 || cs.len() > MAX_CANDLES {
        return Err(invalid(format!(
            "Send 2 to {MAX_CANDLES} candles, got {}.",
            cs.len()
        )));
    }
    let mut out: Vec<C> = Vec::with_capacity(cs.len());
    for (i, c) in cs.iter().enumerate() {
        let k = match c {
            Candle::Row(r) if r.len() >= 5 => {
                let t = time(&r[0]).ok_or_else(|| invalid(format!("candle {i}: bad time.")))?;
                C {
                    t,
                    o: price(&r[1], i, "open")?,
                    h: price(&r[2], i, "high")?,
                    l: price(&r[3], i, "low")?,
                    c: price(&r[4], i, "close")?,
                    v: r.get(5).map(|v| price(v, i, "volume")).transpose()?,
                }
            }
            Candle::Row(_) => {
                return Err(invalid(format!(
                    "candle {i}: a row needs time, open, high, low and close."
                )));
            }
            Candle::Obj(o) => C {
                t: o.t,
                o: price(&o.o, i, "open")?,
                h: price(&o.h, i, "high")?,
                l: price(&o.l, i, "low")?,
                c: price(&o.c, i, "close")?,
                v: o.v.as_ref().map(|v| price(v, i, "volume")).transpose()?,
            },
        };
        if k.h < k.o.max(k.c) || k.l > k.o.min(k.c) {
            return Err(invalid(format!(
                "candle {i}: high must be at least open and close, and low at most both."
            )));
        }
        if let Some(prev) = out.last()
            && k.t <= prev.t
        {
            return Err(invalid(format!(
                "candle {i}: time must be after the previous candle."
            )));
        }
        out.push(k);
    }
    Ok(out)
}

fn periods(field: &str, p: &Option<Vec<u32>>, default: &[u32]) -> Result<Vec<usize>, ApiError> {
    let v = p.clone().unwrap_or_else(|| default.to_vec());
    if v.len() > 4 || v.iter().any(|n| !(2..=500).contains(n)) {
        return Err(ApiError::new(
            &INVALID_OPTION,
            format!("{field} takes up to 4 periods, each 2 to 500."),
        )
        .with_field(field));
    }
    Ok(v.into_iter().map(|n| n as usize).collect())
}

async fn render(i: ChartIn, ctx: Ctx) -> Result<ImageOut, ApiError> {
    let o = opts::opts(i.format, i.scale, Format::Png)?;
    let candles = parse(&i.candles)?;
    let width = i.width.unwrap_or(1200);
    let height = i.height.unwrap_or(675);
    if !(480..=2000).contains(&width) {
        return Err(opts::invalid("width", "width must be 480 to 2,000."));
    }
    if !(320..=1200).contains(&height) {
        return Err(opts::invalid("height", "height must be 320 to 1,200."));
    }
    if i.price_decimals.is_some_and(|d| d > 12) {
        return Err(opts::invalid(
            "price_decimals",
            "price_decimals must be 0 to 12.",
        ));
    }
    let cfg = draw::Cfg {
        symbol: opts::text("symbol", &i.symbol, 24)?,
        interval: opts::text("interval", i.interval.as_deref().unwrap_or(""), 8)?,
        dark: i.theme.unwrap_or_default() == Theme::Dark,
        width,
        height,
        decimals: i.price_decimals.map(usize::from),
        sma: periods("sma", &i.sma, &[7, 25, 99])?,
        ema: periods("ema", &i.ema, &[])?,
        bollinger: i.bollinger.unwrap_or(false),
        volume: i.volume.unwrap_or(true),
        white_label: ctx.white_label,
        brand: match &i.brand_name {
            Some(b) => Some(opts::text("brand_name", b, 24)?),
            None => None,
        },
    };
    let (svg, alt) = draw::draw(&candles, &cfg);
    opts::finish(svg, width, height, o, alt)
}

pub fn render_v1() -> Api {
    Api::builder::<ChartIn, ImageOut>("multi.chart.render", "1.0.0")
        .summary("OHLCV candles to a candlestick chart image")
        .description(
            "Draws candles, volume and optional moving averages or Bollinger bands in the Binance look, dark or light, as PNG or SVG. \
             Send Binance kline rows, CoinGecko OHLC rows or objects; the API reads no market data itself. The image carries a notice: for analytics, research and educational use only; not for legal, tax or accounting use.",
        )
        .errors(&[
            &crate::errors::INVALID_CANDLES,
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::INVALID_OPTION,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.chart.render.v1.json"))
        .handler_async(render)
}
