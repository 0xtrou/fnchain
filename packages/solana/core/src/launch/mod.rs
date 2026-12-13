//! `solana.card.launch`: a new token's details to a share image for Telegram bots.
//! Send supply and both authority flags and the call is pure. Leave any of them out
//! and the mint account is read once from mainnet.

mod draw;

use crate::errors::{INVALID_MINT, INVALID_NUMBER, INVALID_OPTION, MINT_NOT_FOUND, RENDER_FAILED};
use fnchain_shared_core::ApiError;
use fnchain_shared_engine::{Api, Ctx};
use fnchain_shared_render::fmt::is_decimal;
use fnchain_shared_render::{Format, ImageOut, Opts, image};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

const B58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// A decimal string such as `"1000000000"`, or a JSON number.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Num {
    Text(String),
    Int(i64),
    Float(f64),
}

impl Num {
    fn text(&self, field: &str) -> Result<String, ApiError> {
        let s = match self {
            Num::Text(s) => s.trim().to_string(),
            Num::Int(i) => i.to_string(),
            Num::Float(f) if f.is_finite() => format!("{f}"),
            Num::Float(_) => String::new(),
        };
        let frac_ok = s.split_once('.').is_none_or(|(_, f)| f.len() <= 18);
        if is_decimal(&s) && frac_ok && !s.contains(['-', '+', 'e']) {
            Ok(s)
        } else {
            Err(ApiError::new(
                &INVALID_NUMBER,
                format!("{field} must be a plain decimal such as \"85.0\"."),
            )
            .with_field(field))
        }
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LaunchIn {
    /// Token name, at most 32 characters.
    pub name: String,
    /// Ticker without `$`, at most 12 characters.
    pub symbol: String,
    /// Mint address, base58.
    pub mint: String,
    /// Total supply in whole tokens, a decimal string. Read from the mint when left out.
    pub supply: Option<Num>,
    /// Whether the mint authority is revoked. Read from the mint when left out.
    pub mint_authority_revoked: Option<bool>,
    /// Whether the freeze authority is revoked. Read from the mint when left out.
    pub freeze_authority_revoked: Option<bool>,
    /// Initial liquidity, a decimal string.
    pub liquidity: Option<Num>,
    /// Asset of the liquidity. Default `SOL`. At most 8 characters.
    pub liquidity_asset: Option<String>,
    /// Fully diluted valuation in USD, a decimal string.
    pub fdv_usd: Option<Num>,
    /// Share of the liquidity pool tokens that are burned, 0 to 100.
    pub lp_burned_percent: Option<Num>,
    /// Share of supply held by the 10 largest holders, 0 to 100.
    pub top10_percent: Option<Num>,
    /// One line under the name, at most 60 characters.
    pub description: Option<String>,
    /// Where it launched, such as `Raydium`. At most 24 characters.
    pub venue: Option<String>,
    /// Launch time, Unix milliseconds.
    pub launched_at: Option<i64>,
    /// `png` (default) or `svg`.
    pub format: Option<Format>,
    /// Pixels per unit, 1 or 2. Default 1.
    pub scale: Option<u32>,
    /// Footer text for accounts with the white-label perk. Ignored for others.
    pub brand_name: Option<String>,
}

pub(crate) struct Card {
    pub name: String,
    pub symbol: String,
    pub mint: String,
    pub supply: String,
    pub decimals: Option<u8>,
    pub mint_revoked: bool,
    pub freeze_revoked: bool,
    pub liquidity: Option<(String, String)>,
    pub fdv: Option<String>,
    pub lp_burned: Option<String>,
    pub top10: Option<String>,
    pub description: Option<String>,
    pub venue: Option<String>,
    pub launched_at: Option<i64>,
    pub white_label: bool,
    pub brand: Option<String>,
}

fn invalid(field: &str, msg: impl Into<String>) -> ApiError {
    ApiError::new(&INVALID_OPTION, msg).with_field(field)
}

fn text(field: &str, s: &str, max: usize) -> Result<String, ApiError> {
    let t = s.trim();
    if t.is_empty() || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(invalid(
            field,
            format!("{field} must be 1 to {max} characters without control characters."),
        ));
    }
    Ok(t.to_string())
}

/// 32 bytes in base58.
pub(crate) fn valid_mint(s: &str) -> bool {
    if !(32..=44).contains(&s.len()) {
        return false;
    }
    let mut bytes: Vec<u8> = Vec::new();
    for c in s.bytes() {
        let Some(v) = B58.iter().position(|b| *b == c) else {
            return false;
        };
        let mut carry = v;
        for b in bytes.iter_mut() {
            carry += usize::from(*b) * 58;
            *b = (carry & 0xff) as u8;
            carry >>= 8;
        }
        while carry > 0 {
            bytes.push((carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let zeros = s.bytes().take_while(|c| *c == b'1').count();
    bytes.len() + zeros == 32
}

fn percent(field: &str, n: &Option<Num>) -> Result<Option<String>, ApiError> {
    let Some(n) = n else { return Ok(None) };
    let t = n.text(field)?;
    let whole: u32 = t
        .split('.')
        .next()
        .and_then(|w| w.parse().ok())
        .unwrap_or(101);
    if whole > 100
        || (whole == 100
            && t.split_once('.')
                .is_some_and(|(_, f)| f.bytes().any(|b| b != b'0')))
    {
        return Err(invalid(field, format!("{field} must be 0 to 100.")));
    }
    Ok(Some(t))
}

/// `raw` base units with `decimals` places as a decimal string, with no float.
pub(crate) fn ui_amount(raw: &str, decimals: u8) -> Option<String> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let d = usize::from(decimals);
    let padded = format!("{raw:0>width$}", width = d + 1);
    let (int, frac) = padded.split_at(padded.len() - d);
    let int = int.trim_start_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    let frac = frac.trim_end_matches('0');
    Some(if frac.is_empty() {
        int.to_string()
    } else {
        format!("{int}.{frac}")
    })
}

struct Mint {
    supply: String,
    decimals: u8,
    mint_revoked: bool,
    freeze_revoked: bool,
}

async fn read_mint(ctx: &Ctx, mint: &str) -> Result<Mint, ApiError> {
    let r = ctx
        .rpc(
            "solana:mainnet",
            "getAccountInfo",
            json!([mint, { "encoding": "jsonParsed" }]),
        )
        .await?;
    let value = r.get("value").filter(|v| !v.is_null());
    let data = value.and_then(|v| v.get("data"));
    let program = data.and_then(|d| d.get("program")).and_then(Value::as_str);
    let parsed = data.and_then(|d| d.get("parsed"));
    let info = parsed.and_then(|p| p.get("info"));
    let is_mint = parsed.and_then(|p| p.get("type")).and_then(Value::as_str) == Some("mint");
    let (Some(info), true, Some("spl-token" | "spl-token-2022")) = (info, is_mint, program) else {
        return Err(ApiError::new(
            &MINT_NOT_FOUND,
            "No SPL Token mint at this address.",
        ));
    };
    let decimals = info
        .get("decimals")
        .and_then(Value::as_u64)
        .and_then(|d| u8::try_from(d).ok());
    let raw = info.get("supply").and_then(Value::as_str);
    let (Some(decimals), Some(raw)) = (decimals, raw) else {
        return Err(ApiError::upstream(
            "the node sent an unexpected mint account",
        ));
    };
    let supply = ui_amount(raw, decimals)
        .ok_or_else(|| ApiError::upstream("the node sent an unexpected supply"))?;
    Ok(Mint {
        supply,
        decimals,
        mint_revoked: info.get("mintAuthority").is_none_or(Value::is_null),
        freeze_revoked: info.get("freezeAuthority").is_none_or(Value::is_null),
    })
}

async fn render(i: LaunchIn, ctx: Ctx) -> Result<ImageOut, ApiError> {
    let opts = Opts::new(i.format.unwrap_or_default(), i.scale)
        .map_err(|_| invalid("scale", "scale must be 1 or 2."))?;
    let mint = i.mint.trim().to_string();
    if !valid_mint(&mint) {
        return Err(
            ApiError::new(&INVALID_MINT, "mint is not a 32-byte base58 address.")
                .with_field("mint"),
        );
    }
    let name = text("name", &i.name, 32)?;
    let symbol = text("symbol", i.symbol.trim_start_matches('$'), 12)?;
    let given_supply = i.supply.as_ref().map(|s| s.text("supply")).transpose()?;
    let (supply, decimals, mint_revoked, freeze_revoked) = match (
        &given_supply,
        i.mint_authority_revoked,
        i.freeze_authority_revoked,
    ) {
        (Some(s), Some(m), Some(f)) => (s.clone(), None, m, f),
        _ => {
            let on = read_mint(&ctx, &mint).await?;
            (
                given_supply.unwrap_or(on.supply),
                Some(on.decimals),
                i.mint_authority_revoked.unwrap_or(on.mint_revoked),
                i.freeze_authority_revoked.unwrap_or(on.freeze_revoked),
            )
        }
    };
    let liquidity = match &i.liquidity {
        Some(l) => Some((
            l.text("liquidity")?,
            text(
                "liquidity_asset",
                i.liquidity_asset.as_deref().unwrap_or("SOL"),
                8,
            )?,
        )),
        None => None,
    };
    let card = Card {
        name,
        symbol,
        mint,
        supply,
        decimals,
        mint_revoked,
        freeze_revoked,
        liquidity,
        fdv: i.fdv_usd.as_ref().map(|f| f.text("fdv_usd")).transpose()?,
        lp_burned: percent("lp_burned_percent", &i.lp_burned_percent)?,
        top10: percent("top10_percent", &i.top10_percent)?,
        description: i
            .description
            .as_deref()
            .map(|d| text("description", d, 60))
            .transpose()?,
        venue: i
            .venue
            .as_deref()
            .map(|v| text("venue", v, 24))
            .transpose()?,
        launched_at: i.launched_at,
        white_label: ctx.white_label,
        brand: i
            .brand_name
            .as_deref()
            .map(|b| text("brand_name", b, 24))
            .transpose()?,
    };
    let (svg, alt) = draw::draw(&card);
    image::finish(svg, draw::W, draw::H, opts, alt).map_err(|e| match e {
        fnchain_shared_render::RenderError::BadScale => invalid("scale", "scale must be 1 or 2."),
        other => ApiError::new(&RENDER_FAILED, other.to_string()),
    })
}

pub fn card_v1() -> Api {
    Api::builder::<LaunchIn, ImageOut>("solana.card.launch", "1.0.0")
        .summary("New token details to a launch card image")
        .description(
            "Draws a 1200 by 630 launch card: name, ticker, mint address, a security checklist (mint and freeze authority, burned liquidity, top holders) and stats. \
             Send supply and both authority flags to keep the call pure; leave any out and the mint is read from mainnet once. The names and numbers on the card are the ones you send. The card is for analytics, research and educational use only; it is not a legal record or investment advice.",
        )
        .errors(&[
            &crate::errors::INVALID_MINT,
            &crate::errors::INVALID_NUMBER,
            &crate::errors::INVALID_OPTION,
            &crate::errors::MINT_NOT_FOUND,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/solana.card.launch.v1.json"))
        .handler_async(render)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mint_addresses() {
        assert!(valid_mint("DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263"));
        assert!(valid_mint("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"));
        assert!(valid_mint("11111111111111111111111111111111"));
        for bad in [
            "",
            "abc",
            "0OIl0OIl0OIl0OIl0OIl0OIl0OIl0OIl0OIl",
            "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
        ] {
            assert!(!valid_mint(bad), "{bad}");
        }
    }

    #[test]
    fn raw_supply_to_ui() {
        assert_eq!(
            ui_amount("8799426279613281300", 5).as_deref(),
            Some("87994262796132.813")
        );
        assert_eq!(
            ui_amount("8196139805059775", 6).as_deref(),
            Some("8196139805.059775")
        );
        assert_eq!(ui_amount("5", 3).as_deref(), Some("0.005"));
        assert_eq!(ui_amount("1000", 3).as_deref(), Some("1"));
        assert_eq!(ui_amount("12", 0).as_deref(), Some("12"));
        assert_eq!(ui_amount("1x", 0), None);
    }
}
