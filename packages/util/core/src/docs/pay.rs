//! Payment methods on an invoice: a validated address, the payment URI wallets read
//! (EIP-681, Solana Pay, BIP-21, TON transfer) and its QR code as inline SVG.

use super::dec::Dec;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const B58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayTo {
    /// `evm:<chain id>` such as `evm:1`, or `solana`, `bitcoin`, `ton`.
    pub chain: String,
    /// Recipient address.
    pub address: String,
    /// Token contract, mint or jetton master. Leave out for the chain's native coin.
    pub token: Option<String>,
    /// Asset symbol shown to the payer, at most 12 characters.
    pub asset: String,
    /// Amount in the smallest unit (wei, lamports, sats, nanoton or token units), an integer string.
    pub amount: String,
    /// Decimals of the asset, 0 to 18.
    pub decimals: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PaymentUri {
    pub chain: String,
    pub asset: String,
    /// Amount as a decimal string, for display.
    pub amount: String,
    /// The URI a wallet opens. It is also the content of the QR code.
    pub uri: String,
}

fn hex_address(s: &str) -> bool {
    s.len() == 42 && s.starts_with("0x") && s[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn base58_32(s: &str) -> bool {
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
    bytes.len() + s.bytes().take_while(|c| *c == b'1').count() == 32
}

fn bitcoin_address(s: &str) -> bool {
    let legacy = (26..=35).contains(&s.len())
        && s.bytes().all(|b| B58.contains(&b))
        && (s.starts_with('1') || s.starts_with('3'));
    let segwit = (14..=90).contains(&s.len())
        && (s.starts_with("bc1") || s.starts_with("tb1"))
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    legacy || segwit
}

fn ton_address(s: &str) -> bool {
    let friendly = s.len() == 48
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let raw = s.len() == 66 && s.starts_with("0:") && s[2..].bytes().all(|b| b.is_ascii_hexdigit());
    friendly || raw
}

/// The error text when the method is not usable, else the URI.
pub fn uri(p: &PayTo) -> Result<PaymentUri, String> {
    let amount = Dec::from_units(&p.amount, u32::from(p.decimals))
        .filter(|a| a.m > 0)
        .ok_or("amount must be a positive integer in the smallest unit, with decimals 0 to 18")?;
    let shown = amount.text();
    let (a, t) = (p.address.as_str(), p.token.as_deref());
    let uri = match p.chain.split_once(':') {
        Some(("evm", id))
            if !id.is_empty() && id.len() <= 12 && id.bytes().all(|b| b.is_ascii_digit()) =>
        {
            if !hex_address(a) || t.is_some_and(|t| !hex_address(t)) {
                return Err("an EVM address is 0x and 40 hex digits".into());
            }
            match t {
                None => format!("ethereum:{a}@{id}?value={}", p.amount),
                Some(t) => format!(
                    "ethereum:{t}@{id}/transfer?address={a}&uint256={}",
                    p.amount
                ),
            }
        }
        _ if p.chain == "solana" => {
            if !base58_32(a) || t.is_some_and(|t| !base58_32(t)) {
                return Err("a Solana address is 32 bytes in base58".into());
            }
            match t {
                None => format!("solana:{a}?amount={shown}"),
                Some(t) => format!("solana:{a}?amount={shown}&spl-token={t}"),
            }
        }
        _ if p.chain == "bitcoin" => {
            if !bitcoin_address(a) || t.is_some() || p.decimals != 8 {
                return Err(
                    "a Bitcoin payment is a Bitcoin address, no token and 8 decimals".into(),
                );
            }
            format!("bitcoin:{a}?amount={shown}")
        }
        _ if p.chain == "ton" => {
            if !ton_address(a) || t.is_some_and(|t| !ton_address(t)) {
                return Err(
                    "a TON address is 48 URL-safe base64 characters or 0: and 64 hex digits".into(),
                );
            }
            match t {
                None => format!("ton://transfer/{a}?amount={}", p.amount),
                Some(t) => format!("ton://transfer/{a}?amount={}&jetton={t}", p.amount),
            }
        }
        _ => return Err("chain must be evm:<id>, solana, bitcoin or ton".into()),
    };
    Ok(PaymentUri {
        chain: p.chain.clone(),
        asset: p.asset.clone(),
        amount: shown,
        uri,
    })
}

/// The QR code of `text` as an `<svg>` element, 132 pixels square, dark modules on white.
pub fn qr_svg(text: &str) -> Option<String> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let svg = code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(132, 132)
        .quiet_zone(true)
        .dark_color(qrcode::render::svg::Color("#0A0A0A"))
        .light_color(qrcode::render::svg::Color("#FFFFFF"))
        .build();
    svg.find("<svg").map(|i| svg[i..].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pay(chain: &str, address: &str, token: Option<&str>, amount: &str, decimals: u8) -> PayTo {
        PayTo {
            chain: chain.into(),
            address: address.into(),
            token: token.map(Into::into),
            asset: "X".into(),
            amount: amount.into(),
            decimals,
        }
    }

    #[test]
    fn evm_uris_follow_eip_681() {
        let a = "0x1111111111111111111111111111111111111111";
        let usdc = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
        assert_eq!(
            uri(&pay("evm:1", a, None, "1000000000000000000", 18))
                .unwrap()
                .uri,
            format!("ethereum:{a}@1?value=1000000000000000000")
        );
        assert_eq!(
            uri(&pay("evm:1", a, Some(usdc), "2500000", 6)).unwrap().uri,
            format!("ethereum:{usdc}@1/transfer?address={a}&uint256=2500000")
        );
    }

    #[test]
    fn other_chains() {
        let sol = "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263";
        let usdc = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
        assert_eq!(
            uri(&pay("solana", sol, Some(usdc), "2500000", 6))
                .unwrap()
                .uri,
            format!("solana:{sol}?amount=2.500000&spl-token={usdc}")
        );
        let btc = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
        assert_eq!(
            uri(&pay("bitcoin", btc, None, "150000", 8)).unwrap().uri,
            format!("bitcoin:{btc}?amount=0.00150000")
        );
        assert!(uri(&pay("bitcoin", btc, None, "150000", 6)).is_err());
        assert!(uri(&pay("evm:1", "0x12", None, "1", 18)).is_err());
        assert!(uri(&pay("dogecoin", "D", None, "1", 8)).is_err());
        assert!(
            uri(&pay(
                "evm:1",
                "0x1111111111111111111111111111111111111111",
                None,
                "0",
                18
            ))
            .is_err()
        );
    }

    #[test]
    fn qr_is_an_svg() {
        let s = qr_svg("bitcoin:bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq?amount=0.0015").unwrap();
        assert!(s.starts_with("<svg") && s.contains("</svg>"));
        assert_eq!(qr_svg("same").unwrap(), qr_svg("same").unwrap());
    }
}
