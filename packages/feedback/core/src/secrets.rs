//! Detects text that looks like a secret (ADR-006: never accept or store keys,
//! seeds or mnemonics). Best effort and deliberately narrow: a transaction hash
//! or a signature is the same shape as a private key, and agents report those
//! all the time, so long hex and base58 strings only count when a word such as
//! "private key" or "seed" comes right before them.

const CONTEXT_WORDS: [&str; 9] = [
    "private key",
    "private_key",
    "privatekey",
    "privkey",
    "priv_key",
    "secret key",
    "secret_key",
    "secretkey",
    "seed",
];

/// Words that never appear in a recovery phrase but do appear in sentences.
const PROSE_WORDS: [&str; 34] = [
    "the", "a", "an", "is", "are", "was", "were", "it", "this", "that", "to", "of", "in", "on",
    "for", "with", "and", "or", "but", "not", "i", "you", "we", "my", "be", "has", "have", "had",
    "if", "as", "at", "by", "when", "because",
];

fn is_base58(c: char) -> bool {
    c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | 'I' | 'l')
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
}

/// Why a text looks like a secret, or `None`.
pub fn detect(text: &str) -> Option<&'static str> {
    pem(text)
        .or_else(|| platform_keys(text))
        .or_else(|| extended_key(text))
        .or_else(|| wif(text))
        .or_else(|| keyword_then_key(text))
        .or_else(|| byte_array(text))
        .or_else(|| mnemonic(text))
}

fn pem(text: &str) -> Option<&'static str> {
    let t = text.to_ascii_uppercase();
    (t.contains("-----BEGIN") && t.contains("PRIVATE KEY")).then_some("private key block")
}

/// Our own credentials: API keys and session tokens.
fn platform_keys(text: &str) -> Option<&'static str> {
    for t in tokens(text) {
        for p in ["snapfzz_live_", "snapfzz_test_"] {
            if let Some(rest) = t.strip_prefix(p)
                && rest.len() >= 20
            {
                return Some("API key");
            }
        }
    }
    text.contains("snapfzzs.").then(|| {
        let after = text.split("snapfzzs.").nth(1).unwrap_or("");
        let n = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .count();
        (n >= 40).then_some("session token")
    })?
}

/// BIP32 extended private key: `xprv…`, `yprv…`, `zprv…`, `tprv…`.
fn extended_key(text: &str) -> Option<&'static str> {
    tokens(text)
        .any(|t| {
            t.len() >= 100
                && ["xprv", "yprv", "zprv", "tprv"]
                    .iter()
                    .any(|p| t.starts_with(p))
                && t.chars().all(is_base58)
        })
        .then_some("extended private key")
}

/// Bitcoin wallet import format: 51 characters starting with `5`, or 52 with `K` or `L`.
fn wif(text: &str) -> Option<&'static str> {
    tokens(text)
        .any(|t| {
            let shape = (t.len() == 51 && t.starts_with('5'))
                || (t.len() == 52 && (t.starts_with('K') || t.starts_with('L')));
            shape && t.chars().all(is_base58)
        })
        .then_some("Bitcoin private key")
}

fn looks_like_key(token: &str) -> bool {
    let hex = token.strip_prefix("0x").unwrap_or(token);
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        || (token.len() >= 43 && token.chars().all(is_base58))
}

/// A long hex or base58 string within 80 characters after "private key", "seed", …
fn keyword_then_key(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    for w in CONTEXT_WORDS {
        let mut from = 0;
        while let Some(i) = lower[from..].find(w) {
            let start = from + i + w.len();
            let window: String = text
                .chars()
                .skip(lower[..start].chars().count())
                .take(80)
                .collect();
            if tokens(&window).any(looks_like_key) {
                return Some("private key");
            }
            from = start;
        }
    }
    None
}

/// A Solana keypair file: `[12,34,…]` with at least 64 byte values.
fn byte_array(text: &str) -> Option<&'static str> {
    let mut run = 0;
    let mut cur = String::new();
    let flush = |cur: &mut String, run: &mut usize| {
        if !cur.is_empty() {
            match cur.parse::<u16>() {
                Ok(n) if n <= 255 => *run += 1,
                _ => *run = 0,
            }
            cur.clear();
        }
    };
    for c in text.chars() {
        if c.is_ascii_digit() {
            cur.push(c);
        } else if c == ',' || c.is_whitespace() || c == '[' || c == ']' {
            flush(&mut cur, &mut run);
            if run >= 64 {
                return Some("secret key bytes");
            }
            if !(c == ',' || c.is_whitespace() || c == '[' || c == ']') {
                run = 0;
            }
        } else {
            cur.clear();
            run = 0;
        }
    }
    flush(&mut cur, &mut run);
    (run >= 64).then_some("secret key bytes")
}

/// A run of lowercase words (3 to 8 letters each, none of them everyday
/// function words) that is exactly 12, 15, 18, 21 or 24 long, or any run of 12
/// or more when the text says it is a recovery phrase.
fn mnemonic(text: &str) -> Option<&'static str> {
    let mut runs: Vec<usize> = Vec::new();
    for line in text.lines() {
        let mut run = 0usize;
        for w in line.split_whitespace() {
            let word = (3..=8).contains(&w.len())
                && w.chars().all(|c| c.is_ascii_lowercase())
                && !PROSE_WORDS.contains(&w);
            if word {
                run += 1;
            } else {
                runs.push(run);
                run = 0;
            }
        }
        runs.push(run);
    }
    let lower = text.to_ascii_lowercase();
    let says_phrase = [
        "mnemonic",
        "recovery phrase",
        "seed phrase",
        "secret phrase",
        "backup phrase",
    ]
    .iter()
    .any(|k| lower.contains(k));
    runs.into_iter()
        .any(|n| matches!(n, 12 | 15 | 18 | 21 | 24) || (says_phrase && n >= 12))
        .then_some("recovery phrase")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX64: &str = "4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318";

    #[test]
    fn catches_secrets() {
        let key = format!("snapfzz_live_{}", "A1".repeat(22));
        let cases = [
            "-----BEGIN PRIVATE KEY-----\nMIIE\n-----END PRIVATE KEY-----".to_string(),
            "-----BEGIN OPENSSH PRIVATE KEY-----".to_string(),
            format!("my call used {key} and failed"),
            format!("Authorization: Bearer {}", key.replace("live", "test")),
            format!("private key: {HEX64}"),
            format!("privateKey=0x{HEX64}"),
            format!("seed {HEX64}"),
            "5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ".to_string(),
            "L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ".to_string(),
            format!("xprv{}", "9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi"),
            format!("[{}]", (0..64).map(|i| (i * 3 % 256).to_string()).collect::<Vec<_>>().join(",")),
            "abandon ability about above absent absorb abstract absurd accident account accuse achieve".to_string(),
        ];
        for c in &cases {
            assert!(detect(c).is_some(), "should reject: {c}");
        }
        assert!(
            detect(&format!("snapfzzs.{}", "a".repeat(60))).is_some(),
            "session token"
        );
    }

    #[test]
    fn allows_what_agents_really_report() {
        let cases = [
            format!("tx 0x{HEX64} decoded the wrong chain id"),
            format!("hash {HEX64} is not found"),
            "address 0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045 returned the wrong balance".into(),
            "signature 5VERv8NMvzbJMEkV8xnrLkEaWRtSz9CosKDYjCJjBRnbJLgp8uirBgmQpjKhoR4tjF3ZpRzrFmBV6UjKdiSZkQUW is rejected".into(),
            "the output should have been shorter because the input only had two items and I expected a single number".into(),
            "Expected `chainId` to be 1 but got 10. The API said evm.tx.decode@1.0.0.".into(),
            "numbers [1, 2, 3, 4, 5] were returned in the wrong order".into(),
            "an API key is required but snapfzz_live_ alone is not one".into(),
            "".into(),
        ];
        for c in &cases {
            assert_eq!(detect(c), None, "should accept: {c}");
        }
    }

    #[test]
    fn prose_with_many_short_words_is_fine() {
        let sentence = "please check whether response includes fields named gas limit price nonce value data chain id";
        assert_eq!(detect(sentence), None);
    }
}
