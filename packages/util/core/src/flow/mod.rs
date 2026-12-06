//! `multi.flow.render`: a transfer list to a money-flow diagram (Sankey bands between
//! address cards, one column per hop). Names on the cards come from the caller.

mod draw;
mod graph;

use crate::chart::Theme;
use crate::num::{Num, scaled};
use crate::opts;
use graph::{Edge, Graph, MAX_NODES, MAX_TRANSFERS, Node, invalid};
use schemars::JsonSchema;
use serde::Deserialize;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::{Api, Ctx};
use snapfzz_shared_render::{Format, ImageOut};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Transfer {
    /// Sender address or account. At most 80 characters.
    pub from: String,
    /// Receiver address or account. At most 80 characters.
    pub to: String,
    /// Amount in the asset's own unit, a positive decimal string.
    pub amount: Num,
    /// Asset symbol, such as `ETH` or `USDC`. At most 12 characters.
    pub asset: String,
    /// Value in USD at the time of the transfer, a decimal string. Needed on every transfer when assets differ.
    pub usd: Option<Num>,
    /// Chain of the sender, such as `ethereum` or `solana`. Colours the badge.
    pub from_chain: Option<String>,
    /// Chain of the receiver. When it differs from `from_chain` the transfer is drawn as a bridge.
    pub to_chain: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Label {
    pub address: String,
    /// Name to show on the card, at most 32 characters. You provide it; Snapfzz does not label addresses.
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FlowIn {
    /// 1 to 200 transfers between at most 60 addresses.
    pub transfers: Vec<Transfer>,
    /// Names for addresses, up to 60.
    pub labels: Option<Vec<Label>>,
    /// Title, at most 40 characters. Default `Fund flow`.
    pub title: Option<String>,
    /// `dark` (default) or `light`.
    pub theme: Option<Theme>,
    /// Image width, 800 to 2,400. Default: fits the number of hops, at least 1,400.
    pub width: Option<u32>,
    /// `svg` (default) or `png`.
    pub format: Option<Format>,
    /// Pixels per unit, 1 or 2. Default 1.
    pub scale: Option<u32>,
    /// Footer text for accounts with the white-label perk. Ignored for others.
    pub brand_name: Option<String>,
}

fn key(address: &str) -> String {
    if address.starts_with("0x") {
        address.to_ascii_lowercase()
    } else {
        address.to_string()
    }
}

fn check_text(field: &str, s: &str, max: usize) -> Result<String, ApiError> {
    let t = s.trim();
    if t.is_empty() || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(invalid(format!(
            "{field} must be 1 to {max} characters without control characters."
        )));
    }
    Ok(t.to_string())
}

fn chain_of(c: &Option<String>) -> Result<Option<String>, ApiError> {
    c.as_deref()
        .map(|c| check_text("chain", c, 24).map(|s| s.to_lowercase()))
        .transpose()
}

fn build(i: &FlowIn) -> Result<Graph, ApiError> {
    if i.transfers.is_empty() || i.transfers.len() > MAX_TRANSFERS {
        return Err(invalid(format!(
            "Send 1 to {MAX_TRANSFERS} transfers, got {}.",
            i.transfers.len()
        )));
    }
    let usd_mode = i.transfers.iter().all(|t| t.usd.is_some());
    let assets: std::collections::BTreeSet<&str> =
        i.transfers.iter().map(|t| t.asset.trim()).collect();
    if !usd_mode && assets.len() > 1 {
        return Err(invalid(
            "Transfers use more than one asset: add `usd` to every transfer.",
        ));
    }
    let names: BTreeMap<String, String> = i
        .labels
        .iter()
        .flatten()
        .take(60)
        .map(|l| {
            Ok((
                key(l.address.trim()),
                check_text("label name", &l.name, 32)?,
            ))
        })
        .collect::<Result<_, ApiError>>()?;
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    let mut nodes: Vec<Node> = Vec::new();
    let mut merged: BTreeMap<(usize, usize, String), Edge> = BTreeMap::new();
    let mut order: Vec<(usize, usize, String)> = Vec::new();
    for t in &i.transfers {
        let (from, to) = (
            check_text("from", &t.from, 80)?,
            check_text("to", &t.to, 80)?,
        );
        let asset = check_text("asset", &t.asset, 12)?;
        if key(&from) == key(&to) {
            return Err(invalid("A transfer cannot go from an address to itself."));
        }
        let amount_text = t.amount.text("amount")?;
        let amount = scaled(&amount_text)
            .filter(|a| *a > 0)
            .ok_or_else(|| invalid("amount must be above zero."))?;
        let usd = t.usd.as_ref().map(|u| u.f64("usd")).transpose()?;
        if usd.is_some_and(|u| u < 0.0) {
            return Err(invalid("usd must not be negative."));
        }
        let (fc, tc) = (chain_of(&t.from_chain)?, chain_of(&t.to_chain)?);
        let mut node = |addr: &str, chain: &Option<String>| -> Result<usize, ApiError> {
            let k = key(addr);
            if let Some(&n) = index.get(&k) {
                if nodes[n].chain.is_none() {
                    nodes[n].chain = chain.clone();
                }
                return Ok(n);
            }
            if nodes.len() >= MAX_NODES {
                return Err(invalid(format!(
                    "At most {MAX_NODES} addresses can be drawn."
                )));
            }
            nodes.push(Node {
                address: addr.to_string(),
                name: names.get(&k).cloned(),
                chain: chain.clone(),
                bridge: false,
                assets: BTreeMap::new(),
                usd_in: 0.0,
                usd_out: 0.0,
                layer: 0,
            });
            index.insert(k, nodes.len() - 1);
            Ok(nodes.len() - 1)
        };
        let a = node(&from, &fc)?;
        let b = node(&to, &tc.clone().or(fc.clone()))?;
        let bridge = matches!((&fc, &tc), (Some(x), Some(y)) if x != y);
        if bridge {
            nodes[a].bridge = true;
        }
        let over = || invalid("The amounts are too large to add up.");
        let sent = nodes[a].assets.entry(asset.clone()).or_default();
        sent.1 = sent.1.checked_add(amount).ok_or_else(over)?;
        let got = nodes[b].assets.entry(asset.clone()).or_default();
        got.0 = got.0.checked_add(amount).ok_or_else(over)?;
        nodes[a].usd_out += usd.unwrap_or(0.0);
        nodes[b].usd_in += usd.unwrap_or(0.0);
        let k = (a, b, asset.clone());
        match merged.get_mut(&k) {
            Some(e) => {
                e.amount = e.amount.checked_add(amount).ok_or_else(over)?;
                e.usd = match (e.usd, usd) {
                    (Some(x), Some(y)) => Some(x + y),
                    _ => None,
                };
                e.bridge |= bridge;
            }
            None => {
                order.push(k.clone());
                merged.insert(
                    k,
                    Edge {
                        from: a,
                        to: b,
                        asset,
                        amount,
                        usd,
                        value: 0.0,
                        bridge,
                    },
                );
            }
        }
    }
    let mut edges: Vec<Edge> = order
        .into_iter()
        .filter_map(|k| merged.remove(&k))
        .collect();
    for e in &mut edges {
        e.value = if usd_mode {
            e.usd.unwrap_or(0.0)
        } else {
            e.amount as f64 / 1e18
        };
        if e.value <= 0.0 {
            return Err(invalid(
                "Every transfer needs a value above zero to draw its band.",
            ));
        }
    }
    Graph::build(nodes, edges, usd_mode)
}

async fn render(i: FlowIn, ctx: Ctx) -> Result<ImageOut, ApiError> {
    let o = opts::opts(i.format, i.scale, Format::Svg)?;
    if i.width.is_some_and(|w| !(800..=2400).contains(&w)) {
        return Err(opts::invalid("width", "width must be 800 to 2,400."));
    }
    let g = build(&i)?;
    let cfg = draw::Cfg {
        title: opts::text("title", i.title.as_deref().unwrap_or("Fund flow"), 40)?,
        dark: i.theme.unwrap_or_default() == Theme::Dark,
        width: i.width,
        white_label: ctx.white_label,
        brand: i
            .brand_name
            .as_deref()
            .map(|b| opts::text("brand_name", b, 24))
            .transpose()?,
    };
    let (svg, w, h, alt) = draw::draw(&g, &cfg);
    opts::finish(svg, w, h, o, alt)
}

pub fn render_v1() -> Api {
    Api::builder::<FlowIn, ImageOut>("multi.flow.render", "1.0.0")
        .summary("Transfer list to a money-flow diagram")
        .description(
            "Draws address cards in one column per hop with bands whose width follows the USD value (or the amount, for one asset). \
             Bridges between chains are marked, cycles are cut, and names on the cards are the ones you send. Returns SVG by default, PNG on request. The image carries a notice: for analytics, research and educational use only; the diagram is not evidence and not for legal use.",
        )
        .errors(&[
            &crate::errors::INVALID_TRANSFERS,
            &crate::errors::INVALID_DECIMAL,
            &crate::errors::INVALID_OPTION,
            &crate::errors::RENDER_FAILED,
        ])
        .vectors(include_str!("../../../vectors/multi.flow.render.v1.json"))
        .handler_async(render)
}
