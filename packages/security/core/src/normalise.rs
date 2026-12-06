//! Path normalisation for the signature matcher: percent-decoded up to three
//! rounds (so `%252e%252e` cannot hide traversal), backslashes folded to `/`,
//! repeated slashes collapsed, lower-cased. Never fails.

fn hex(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

/// One round of percent-decoding. Malformed escapes are kept as they are.
fn decode_once(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The path as the matcher sees it.
pub fn normalize_path(path: &str) -> String {
    let mut current = path.to_string();
    for _ in 0..3 {
        if !current.contains('%') {
            break;
        }
        let next = decode_once(&current);
        if next == current {
            break;
        }
        current = next;
    }
    let folded = current.replace('\\', "/").to_lowercase();
    let mut out = String::with_capacity(folded.len());
    let mut last_slash = false;
    for c in folded.chars() {
        if c == '/' {
            if last_slash {
                continue;
            }
            last_slash = true;
        } else {
            last_slash = false;
        }
        out.push(c);
    }
    out
}

/// Traversal or a null byte on the raw request target, before any decoding
/// could collapse the evidence.
pub fn raw_traversal(raw_target: &str) -> bool {
    const NEEDLES: [&str; 9] = [
        "../", "..\\", "%2e%2e", ".%2e", "%2e.", "%252e", "..%2f", "..%5c", "%00",
    ];
    let lower = raw_target.to_ascii_lowercase();
    NEEDLES.iter().any(|n| lower.contains(n))
}

/// The raw request target (`/path?query`) and the raw path of a URL string,
/// without parsing it (a URL parser would remove `..` segments). `None` when
/// the string is not an absolute URL.
pub fn split_url(raw_url: &str) -> Option<(&str, &str)> {
    let rest = &raw_url[raw_url.find("://")? + 3..];
    let start = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let target = &rest[start..];
    let target = target.split('#').next().unwrap_or("");
    let path = target.split('?').next().unwrap_or("");
    Some((target, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_folds_and_collapses() {
        assert_eq!(normalize_path("/a%2fb"), "/a/b");
        assert_eq!(normalize_path("/A//B\\C"), "/a/b/c");
        assert_eq!(normalize_path("/%252e%252e/x"), "/../x");
        assert_eq!(normalize_path("/%zz/.env"), "/%zz/.env");
        assert_eq!(normalize_path("/x%"), "/x%");
        assert_eq!(normalize_path("/x%2"), "/x%2");
    }

    #[test]
    fn splits_without_parsing() {
        assert_eq!(
            split_url("https://api.snapfzz.com/a/../b?x=1#f"),
            Some(("/a/../b?x=1", "/a/../b"))
        );
        assert_eq!(split_url("https://h"), Some(("", "")));
        assert_eq!(split_url("https://h?q"), Some(("?q", "")));
        assert_eq!(split_url("not a url"), None);
    }

    #[test]
    fn raw_traversal_forms() {
        for t in [
            "/a/../b",
            "/a/%2E%2E/b",
            "/a/..%5cb",
            "/x%00.png",
            "/%252e%252e/",
        ] {
            assert!(raw_traversal(t), "{t}");
        }
        assert!(!raw_traversal("/v1/evm/tx/decode"));
    }
}
