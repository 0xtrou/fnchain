//! Text handling for search: folding, tokens, light stemming and edit
//! distance. The index and the query use the same functions, so a word is
//! always cut and stemmed the same way on both sides.

/// Words left out of a query when it has other words ("decode *this* tx").
/// The index keeps them, so a query made only of them still finds something.
pub const STOP_WORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "can", "do", "does", "for", "from", "get",
    "give", "how", "i", "in", "into", "is", "it", "make", "me", "my", "need", "no", "not", "of",
    "on", "or", "our", "please", "show", "that", "the", "this", "to", "use", "using", "want", "we",
    "what", "which", "with", "you", "your",
];

pub fn is_stop(w: &str) -> bool {
    STOP_WORDS.contains(&w)
}

/// Latin letters with accents to their base letter (Vietnamese and Western
/// European), and `đ` to `d`. Other characters are kept as they are.
fn fold(c: char) -> char {
    const GROUPS: [(&str, char); 7] = [
        ("àáâãäåāăąạảấầẩẫậắằẳẵặ", 'a'),
        ("èéêëēĕėęěẹẻẽếềểễệ", 'e'),
        ("ìíîïĩīĭįịỉ", 'i'),
        ("òóôõöøōŏőơọỏốồổỗộớờởỡợ", 'o'),
        ("ùúûüũūŭůűųưụủứừửữự", 'u'),
        ("ýÿŷỳỵỷỹ", 'y'),
        ("đðď", 'd'),
    ];
    let lower = c.to_lowercase().next().unwrap_or(c);
    if lower.is_ascii() {
        return lower;
    }
    for (set, base) in GROUPS {
        if set.contains(lower) {
            return base;
        }
    }
    match lower {
        'ç' | 'ć' | 'č' => 'c',
        'ñ' | 'ń' | 'ň' => 'n',
        'ś' | 'š' | 'ß' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        'ł' => 'l',
        'ř' => 'r',
        'ť' => 't',
        other => other,
    }
}

/// Lower-cased, accent-free words: everything that is not a letter or a digit
/// separates words, so `evm.tx.decode`, `amount_in` and `uniswap-v4` split.
/// camelCase splits too (`transferFrom` gives `transfer` and `from`).
pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in text.chars() {
        if c.is_alphanumeric() {
            if c.is_uppercase() && prev_lower && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = c.is_lowercase() || c.is_ascii_digit();
            cur.push(fold(c));
        } else {
            prev_lower = false;
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn is_vowel(b: u8) -> bool {
    matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y')
}

/// Light English stemming: plurals and the common `-ing`, `-ed`, `-e`
/// endings, so `transactions`, `decoding`, `decoded` and `decode` meet. Words
/// of three letters or fewer, and words with digits, are kept as they are.
pub fn stem(w: &str) -> String {
    if w.len() <= 3 || w.bytes().any(|b| b.is_ascii_digit()) || !w.is_ascii() {
        return w.to_string();
    }
    let mut s = w.to_string();
    if let Some(base) = s.strip_suffix("ies").filter(|b| b.len() >= 2) {
        s = format!("{base}y");
    } else if let Some(base) = s.strip_suffix("ied").filter(|b| b.len() >= 2) {
        s = format!("{base}y");
    } else if ["sses", "xes", "ches", "shes", "zes"]
        .iter()
        .any(|e| s.ends_with(e))
    {
        s.truncate(s.len() - 2);
    } else if s.ends_with('s') && !["ss", "us", "is"].iter().any(|e| s.ends_with(e)) {
        s.truncate(s.len() - 1);
    }
    for suffix in ["ing", "ed"] {
        if s.len() >= suffix.len() + 3 && s.ends_with(suffix) {
            let base = &s[..s.len() - suffix.len()];
            if base.bytes().any(is_vowel) {
                s.truncate(base.len());
                // swapping -> swapp -> swap
                let b = s.as_bytes();
                let n = b.len();
                if n >= 2
                    && b[n - 1] == b[n - 2]
                    && !is_vowel(b[n - 1])
                    && !matches!(b[n - 1], b'l' | b's' | b'z')
                {
                    s.truncate(n - 1);
                }
                break;
            }
        }
    }
    if s.len() > 4 && s.ends_with('e') {
        s.truncate(s.len() - 1);
    }
    s
}

/// Words and their stems, in order.
pub fn terms(text: &str) -> Vec<(String, String)> {
    words(text)
        .into_iter()
        .map(|w| {
            let s = stem(&w);
            (w, s)
        })
        .collect()
}

/// Optimal string alignment distance (Levenshtein plus adjacent swaps),
/// stopping early once it is above `max`.
pub fn distance(a: &str, b: &str, max: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    let w = b.len() + 1;
    let mut d = vec![0usize; (a.len() + 1) * w];
    for (j, cell) in d.iter_mut().enumerate().take(w) {
        *cell = j;
    }
    for i in 1..=a.len() {
        d[i * w] = i;
        let mut row_min = usize::MAX;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[(i - 1) * w + j] + 1)
                .min(d[i * w + j - 1] + 1)
                .min(d[(i - 1) * w + j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[(i - 2) * w + j - 2] + 1);
            }
            d[i * w + j] = v;
            row_min = row_min.min(v);
        }
        if row_min > max {
            return max + 1;
        }
    }
    d[a.len() * w + b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_split_ids_snake_and_camel_case() {
        assert_eq!(words("evm.tx.decode"), ["evm", "tx", "decode"]);
        assert_eq!(
            words("amount_in transferFrom"),
            ["amount", "in", "transfer", "from"]
        );
        assert_eq!(
            words("Uniswap-V4 ERC-4337"),
            ["uniswap", "v4", "erc", "4337"]
        );
        assert_eq!(words("Giao dịch được"), ["giao", "dich", "duoc"]);
    }

    #[test]
    fn stems_meet() {
        for (a, b) in [
            ("transactions", "transaction"),
            ("decoding", "decode"),
            ("decoded", "decode"),
            ("queries", "query"),
            ("swapping", "swap"),
            ("prices", "price"),
            ("pricing", "price"),
            ("verified", "verify"),
            ("batches", "batch"),
            ("addresses", "address"),
            ("signatures", "signature"),
        ] {
            assert_eq!(stem(a), stem(b), "{a} / {b}");
        }
        assert_eq!(stem("status"), "status");
        assert_eq!(stem("gas"), "gas");
        assert_eq!(stem("v4"), "v4");
    }

    #[test]
    fn distance_counts_one_edit() {
        assert_eq!(distance("liquidation", "liquidaton", 1), 1);
        assert_eq!(distance("decode", "deocde", 1), 1);
        assert_eq!(distance("merkle", "merkel", 1), 1);
        assert!(distance("decode", "encode", 1) > 1);
    }
}
