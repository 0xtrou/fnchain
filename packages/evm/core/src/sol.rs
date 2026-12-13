//! A small, forgiving reader for Solidity source text. It is not a compiler:
//! it splits source into items (contracts, functions, events ...), keeps the
//! NatSpec comment in front of each, and reads headers. Diagram and NatSpec
//! docs share it. It never evaluates anything and never recurses deeper than
//! the nesting of braces in the text (capped by [`MAX_DEPTH`]).

use crate::errors;
use fnchain_shared_core::{ApiError, ApiResult};

/// Largest source accepted, in bytes.
pub const MAX_SOURCE: usize = 512 * 1024;
/// Deepest brace nesting read.
pub const MAX_DEPTH: usize = 64;

/// One NatSpec comment, split into tags.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Doc {
    pub title: Option<String>,
    pub author: Option<String>,
    pub notice: Option<String>,
    pub dev: Option<String>,
    pub inheritdoc: Option<String>,
    /// `(name, text)`.
    pub params: Vec<(String, String)>,
    /// `(name, text)`; the name is empty for an unnamed return.
    pub returns: Vec<(String, String)>,
    /// `(tag, text)` for `@custom:tag`.
    pub custom: Vec<(String, String)>,
}

/// One top-level item of a source or contract body.
#[derive(Debug, Clone)]
pub struct Item {
    pub doc: Option<Doc>,
    /// Header text with comments removed and whitespace collapsed.
    pub header: String,
    /// Text between the braces, when the item has a block.
    pub body: Option<String>,
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::INVALID_SOURCE, msg).with_field("source")
}

/// Check size and that the text holds something.
pub fn check_source(src: &str) -> ApiResult<()> {
    if src.len() > MAX_SOURCE {
        return Err(bad(format!(
            "Source is at most {MAX_SOURCE} bytes ({} sent).",
            src.len()
        )));
    }
    if src.trim().is_empty() {
        return Err(bad("Source is empty."));
    }
    Ok(())
}

fn starts(c: &[char], i: usize, s: &str) -> bool {
    s.chars()
        .enumerate()
        .all(|(k, ch)| c.get(i + k) == Some(&ch))
}

fn skip_string(c: &[char], mut i: usize) -> usize {
    let q = c[i];
    i += 1;
    while i < c.len() && c[i] != q && c[i] != '\n' {
        if c[i] == '\\' {
            i += 1;
        }
        i += 1;
    }
    (i + 1).min(c.len())
}

/// Index just after the `}` that matches the `{` at `open`.
fn match_brace(c: &[char], open: usize) -> ApiResult<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < c.len() {
        if starts(c, i, "//") {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if starts(c, i, "/*") {
            i += 2;
            while i < c.len() && !starts(c, i, "*/") {
                i += 1;
            }
            i += 2;
            continue;
        }
        match c[i] {
            '"' | '\'' => {
                i = skip_string(c, i);
                continue;
            }
            '{' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(bad(format!("Braces nest deeper than {MAX_DEPTH} levels.")));
                }
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    Err(bad("A `{` is never closed."))
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text with comments removed and string contents blanked, so a scan for
/// calls does not see words inside them.
pub fn code_only(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < c.len() {
        if starts(&c, i, "//") {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if starts(&c, i, "/*") {
            i += 2;
            while i < c.len() && !starts(&c, i, "*/") {
                i += 1;
            }
            i += 2;
            out.push(' ');
        } else if c[i] == '"' || c[i] == '\'' {
            i = skip_string(&c, i);
            out.push_str("\"\"");
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out
}

/// Split text into items. Errors only on unbalanced braces.
pub fn items(src: &str) -> ApiResult<Vec<Item>> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut header = String::new();
    let mut pending: Option<String> = None;
    let mut hdoc: Option<String> = None;
    let mut i = 0;
    while i < c.len() {
        if starts(&c, i, "///") && !starts(&c, i, "////") {
            let mut j = i + 3;
            let mut line = String::new();
            while j < c.len() && c[j] != '\n' {
                line.push(c[j]);
                j += 1;
            }
            let acc = pending.get_or_insert_with(String::new);
            acc.push_str(line.trim());
            acc.push('\n');
            i = j;
            continue;
        }
        if starts(&c, i, "/**") && !starts(&c, i, "/**/") && !starts(&c, i, "/***") {
            let mut j = i + 3;
            let mut text = String::new();
            while j < c.len() && !starts(&c, j, "*/") {
                text.push(c[j]);
                j += 1;
            }
            let cleaned: Vec<&str> = text
                .lines()
                .map(|l| l.trim().trim_start_matches('*').trim())
                .collect();
            pending = Some(cleaned.join("\n"));
            i = j + 2;
            continue;
        }
        if starts(&c, i, "//") {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if starts(&c, i, "/*") {
            i += 2;
            while i < c.len() && !starts(&c, i, "*/") {
                i += 1;
            }
            i += 2;
            continue;
        }
        let ch = c[i];
        if header.trim().is_empty() && !ch.is_whitespace() {
            hdoc = pending.take();
        }
        match ch {
            '"' | '\'' => {
                let end = skip_string(&c, i);
                header.extend(&c[i..end]);
                i = end;
            }
            '{' => {
                let end = match_brace(&c, i)?;
                let depth = header.matches('(').count() as i64 - header.matches(')').count() as i64;
                if depth > 0 {
                    header.extend(&c[i..end]);
                } else {
                    let body: String = c[i + 1..end - 1].iter().collect();
                    out.push(Item {
                        doc: hdoc.take().map(|d| parse_doc(&d)),
                        header: collapse(&header),
                        body: Some(body),
                    });
                    header.clear();
                }
                i = end;
            }
            ';' => {
                if !header.trim().is_empty() {
                    out.push(Item {
                        doc: hdoc.take().map(|d| parse_doc(&d)),
                        header: collapse(&header),
                        body: None,
                    });
                }
                header.clear();
                i += 1;
            }
            '}' => return Err(bad("A `}` has no matching `{`.")),
            _ => {
                header.push(ch);
                i += 1;
            }
        }
    }
    Ok(out)
}

/// Parse the text of a NatSpec comment (comment markers already removed).
pub fn parse_doc(text: &str) -> Doc {
    let mut segs: Vec<(String, String)> = vec![("notice".into(), String::new())];
    for line in text.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix('@') {
            let (tag, body) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            segs.push((tag.to_string(), body.trim().to_string()));
        } else if let Some(last) = segs.last_mut() {
            if !last.1.is_empty() && !l.is_empty() {
                last.1.push(' ');
            }
            last.1.push_str(l);
        }
    }
    let mut d = Doc::default();
    for (tag, body) in segs {
        let body = body.trim().to_string();
        if body.is_empty() {
            continue;
        }
        let some = |old: Option<String>| Some(old.map_or(body.clone(), |o| format!("{o} {body}")));
        match tag.as_str() {
            "notice" => d.notice = some(d.notice.take()),
            "title" => d.title = some(d.title.take()),
            "author" => d.author = some(d.author.take()),
            "dev" => d.dev = some(d.dev.take()),
            "inheritdoc" => d.inheritdoc = Some(body),
            "param" => {
                let (n, t) = body.split_once(char::is_whitespace).unwrap_or((&body, ""));
                d.params.push((n.to_string(), t.trim().to_string()));
            }
            "return" => {
                let (n, t) = body.split_once(char::is_whitespace).unwrap_or((&body, ""));
                d.returns.push((n.to_string(), t.trim().to_string()));
            }
            t if t.starts_with("custom:") => {
                d.custom.push((t["custom:".len()..].to_string(), body));
            }
            _ => {}
        }
    }
    d
}

/// Parameter of a function, event or error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub ty: String,
    pub name: String,
    pub indexed: bool,
}

/// What a header declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decl {
    Contract {
        kind: String,
        name: String,
        is_abstract: bool,
        bases: Vec<String>,
    },
    Function {
        name: String,
        kind: String,
        params: Vec<Param>,
        returns: Vec<Param>,
        visibility: String,
        mutability: String,
        modifiers: Vec<String>,
    },
    Modifier {
        name: String,
        params: Vec<Param>,
    },
    Event {
        name: String,
        params: Vec<Param>,
    },
    Error {
        name: String,
        params: Vec<Param>,
    },
    Struct {
        name: String,
    },
    Enum {
        name: String,
    },
    Variable {
        ty: String,
        name: String,
        visibility: String,
    },
    Other,
}

fn is_ident(s: &str) -> bool {
    let mut ch = s.chars();
    ch.next()
        .is_some_and(|f| f.is_ascii_alphabetic() || f == '_' || f == '$')
        && ch.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// Text inside the first balanced `(...)` of `s`, and what follows it.
fn paren_group(s: &str) -> Option<(&str, &str)> {
    let open = s.find('(')?;
    let mut depth = 0usize;
    for (i, ch) in s[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&s[open + 1..open + i], &s[open + i + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, ch) in s.char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            c if c == sep && depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn params(list: &str) -> Vec<Param> {
    split_top(list, ',')
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let toks: Vec<&str> = p.split_whitespace().collect();
            let indexed = toks.contains(&"indexed");
            let toks: Vec<&str> = toks
                .into_iter()
                .filter(|t| {
                    !matches!(
                        *t,
                        "indexed" | "memory" | "calldata" | "storage" | "payable"
                    )
                })
                .collect();
            let (ty, name) = match toks.as_slice() {
                [] => (String::new(), String::new()),
                [t] => ((*t).to_string(), String::new()),
                [t @ .., n] if is_ident(n) && !t.is_empty() => (t.join(" "), (*n).to_string()),
                all => (all.join(" "), String::new()),
            };
            Param { ty, name, indexed }
        })
        .collect()
}

/// Read a header.
pub fn decl(header: &str) -> Decl {
    let h = header.trim();
    let word = h
        .split(|c: char| c.is_whitespace() || c == '(')
        .next()
        .unwrap_or("");
    let after_word = h[word.len()..].trim_start();
    let name_of = |s: &str| {
        s.split(|c: char| c.is_whitespace() || c == '(' || c == '{')
            .next()
            .unwrap_or("")
            .to_string()
    };
    match word {
        "contract" | "interface" | "library" | "abstract" => {
            let (is_abstract, rest, kind) = if word == "abstract" {
                let r = after_word.strip_prefix("contract").unwrap_or(after_word);
                (true, r.trim_start(), "contract")
            } else {
                (false, after_word, word)
            };
            let name = name_of(rest);
            let bases = rest[name.len()..]
                .trim_start()
                .strip_prefix("is")
                .map(|b| {
                    split_top(b, ',')
                        .into_iter()
                        .map(|x| x.split('(').next().unwrap_or("").trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            Decl::Contract {
                kind: kind.into(),
                name,
                is_abstract,
                bases,
            }
        }
        "function" | "constructor" | "receive" | "fallback" => {
            let (name, rest) = if word == "function" {
                (
                    name_of(after_word),
                    &after_word[name_of(after_word).len()..],
                )
            } else {
                (word.to_string(), after_word)
            };
            let Some((plist, tail)) = paren_group(rest) else {
                return Decl::Other;
            };
            let (attrs, returns) = match find_word(tail, "returns") {
                Some(at) => (
                    &tail[..at],
                    paren_group(&tail[at..])
                        .map(|(r, _)| params(r))
                        .unwrap_or_default(),
                ),
                None => (tail, Vec::new()),
            };
            let (mut visibility, mut mutability, mut modifiers) =
                (String::new(), String::new(), Vec::new());
            for t in split_attrs(attrs) {
                match t.as_str() {
                    "public" | "external" | "internal" | "private" => visibility = t,
                    "view" | "pure" | "payable" => mutability = t,
                    "virtual" => {}
                    t if t.starts_with("override") => {}
                    t => modifiers.push(t.split('(').next().unwrap_or(t).to_string()),
                }
            }
            Decl::Function {
                name,
                kind: word.into(),
                params: params(plist),
                returns,
                visibility,
                mutability,
                modifiers,
            }
        }
        "modifier" => Decl::Modifier {
            name: name_of(after_word),
            params: paren_group(after_word)
                .map(|(p, _)| params(p))
                .unwrap_or_default(),
        },
        "event" | "error" => {
            let name = name_of(after_word);
            let ps = paren_group(after_word)
                .map(|(p, _)| params(p))
                .unwrap_or_default();
            if word == "event" {
                Decl::Event { name, params: ps }
            } else {
                Decl::Error { name, params: ps }
            }
        }
        "struct" => Decl::Struct {
            name: name_of(after_word),
        },
        "enum" => Decl::Enum {
            name: name_of(after_word),
        },
        "pragma" | "import" | "using" | "type" | "" => Decl::Other,
        _ => variable(h),
    }
}

fn find_word(s: &str, w: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && s[i..].starts_with(w) {
            let before = s[..i]
                .chars()
                .last()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_');
            let after = s[i + w.len()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_');
            if before && after {
                return Some(i);
            }
        }
    }
    None
}

fn split_attrs(attrs: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in attrs.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if ch.is_whitespace() && depth == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn variable(h: &str) -> Decl {
    // `=>` inside a mapping type is not an assignment.
    let cut = h
        .char_indices()
        .find(|(i, c)| *c == '=' && !h[i + 1..].starts_with('>'))
        .map_or(h.len(), |(i, _)| i);
    let decl = h[..cut].trim();
    let toks = split_attrs(decl);
    let Some(name) = toks.last().filter(|n| is_ident(n)) else {
        return Decl::Other;
    };
    if toks.len() < 2 {
        return Decl::Other;
    }
    let mut visibility = "internal".to_string();
    let mut ty = Vec::new();
    for t in &toks[..toks.len() - 1] {
        match t.as_str() {
            "public" | "private" | "internal" => visibility = t.clone(),
            "constant" | "immutable" | "override" | "transient" => {}
            _ => ty.push(t.clone()),
        }
    }
    Decl::Variable {
        ty: ty.join(" "),
        name: name.clone(),
        visibility,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;
/// @title Token
/// @notice A token.
contract Token is Base, IThing(1) {
    mapping(address => uint256) public balances;
    uint256 private constant MAX = 10;
    event Sent(address indexed from, uint256 value);
    error Low(uint256 have);
    /// @notice Move tokens.
    /// @dev Reverts when low.
    /// @param to who
    /// @return ok success
    function send(address to, uint256 v) external onlyOwner returns (bool ok) {
        helper(v); // a "brace {" in a comment
        return true;
    }
    function helper(uint256 v) internal pure {}
}
"#;

    #[test]
    fn reads_a_contract() {
        let top = items(SRC).unwrap();
        let c = top
            .iter()
            .find(|i| matches!(decl(&i.header), Decl::Contract { .. }))
            .unwrap();
        let Decl::Contract { name, bases, .. } = decl(&c.header) else {
            panic!()
        };
        assert_eq!(name, "Token");
        assert_eq!(bases, ["Base", "IThing"]);
        assert_eq!(c.doc.as_ref().unwrap().title.as_deref(), Some("Token"));
        let inner = items(c.body.as_deref().unwrap()).unwrap();
        let decls: Vec<Decl> = inner.iter().map(|i| decl(&i.header)).collect();
        assert!(
            matches!(&decls[0], Decl::Variable { name, visibility, .. } if name == "balances" && visibility == "public")
        );
        assert!(matches!(&decls[3], Decl::Error { name, .. } if name == "Low"));
        let Decl::Function {
            name,
            params,
            returns,
            modifiers,
            visibility,
            ..
        } = &decls[4]
        else {
            panic!()
        };
        assert_eq!(
            (
                name.as_str(),
                params.len(),
                returns.len(),
                visibility.as_str()
            ),
            ("send", 2, 1, "external")
        );
        assert_eq!(modifiers, &["onlyOwner"]);
        let d = inner[4].doc.as_ref().unwrap();
        assert_eq!(d.notice.as_deref(), Some("Move tokens."));
        assert_eq!(d.params[0], ("to".to_string(), "who".to_string()));
        assert_eq!(d.returns[0].0, "ok");
    }

    #[test]
    fn rejects_unbalanced() {
        assert!(items("contract A {").is_err());
        assert!(items("}").is_err());
        assert!(check_source("   ").is_err());
    }
}
