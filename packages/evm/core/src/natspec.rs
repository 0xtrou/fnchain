//! `evm.natspec.docs`: NatSpec to Markdown. The input is Solidity source text
//! (comments are read directly) or the `userdoc` and `devdoc` JSON that solc
//! emits. The output is a Markdown page per contract.

use crate::errors;
use crate::sol::{self, Decl, Doc, Param};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NatspecInput {
    /// Solidity source text, up to 512 KiB. Send this, or `userdoc` and `devdoc`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The `userdoc` object of solc's output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub userdoc: Option<Value>,
    /// The `devdoc` object of solc's output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devdoc: Option<Value>,
    /// Contract name for the page title when sending `userdoc` or `devdoc`. Default `Contract`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DocContract {
    pub name: String,
    pub functions: u32,
    pub events: u32,
    pub errors: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NatspecOutput {
    /// One Markdown page: a section per contract.
    pub markdown: String,
    pub contracts: Vec<DocContract>,
    /// Public or external functions with no NatSpec text, as `Contract.name`. Only for source.
    pub undocumented: Vec<String>,
    pub summary: String,
}

#[derive(Default)]
struct Entry {
    heading: String,
    notice: Option<String>,
    dev: Option<String>,
    inheritdoc: Option<String>,
    params: Vec<(String, String, String)>,
    returns: Vec<(String, String, String)>,
    custom: Vec<(String, String)>,
}

#[derive(Default)]
struct Section {
    name: String,
    kind: String,
    title: Option<String>,
    author: Option<String>,
    notice: Option<String>,
    dev: Option<String>,
    custom: Vec<(String, String)>,
    functions: Vec<Entry>,
    events: Vec<Entry>,
    errors: Vec<Entry>,
    variables: Vec<Entry>,
}

type DocPair<'a> = (Vec<&'a Map<String, Value>>, Vec<&'a Map<String, Value>>);

fn sig(name: &str, ps: &[Param]) -> String {
    let list: Vec<String> = ps
        .iter()
        .map(|p| {
            if p.name.is_empty() {
                p.ty.clone()
            } else {
                format!("{} {}", p.ty, p.name)
            }
        })
        .collect();
    format!("{name}({})", list.join(", "))
}

fn param_rows(ps: &[Param], doc: &Doc) -> Vec<(String, String, String)> {
    ps.iter()
        .map(|p| {
            let text = doc
                .params
                .iter()
                .find(|(n, _)| *n == p.name)
                .map(|(_, t)| t.clone())
                .unwrap_or_default();
            (p.name.clone(), p.ty.clone(), text)
        })
        .collect()
}

fn return_rows(ps: &[Param], doc: &Doc) -> Vec<(String, String, String)> {
    ps.iter()
        .enumerate()
        .map(|(i, p)| {
            let text = doc.returns.get(i).map_or(String::new(), |(n, t)| {
                if !p.name.is_empty() && *n == p.name {
                    t.clone()
                } else {
                    format!("{n} {t}").trim().to_string()
                }
            });
            (p.name.clone(), p.ty.clone(), text)
        })
        .collect()
}

fn entry(heading: String, doc: Option<&Doc>, params: &[Param], returns: &[Param]) -> Entry {
    let empty = Doc::default();
    let d = doc.unwrap_or(&empty);
    Entry {
        heading,
        notice: d.notice.clone(),
        dev: d.dev.clone(),
        inheritdoc: d.inheritdoc.clone(),
        params: param_rows(params, d),
        returns: return_rows(returns, d),
        custom: d.custom.clone(),
    }
}

fn has_text(e: &Entry) -> bool {
    e.notice.is_some()
        || e.dev.is_some()
        || e.inheritdoc.is_some()
        || e.params
            .iter()
            .chain(&e.returns)
            .any(|(_, _, d)| !d.is_empty())
}

/// A function seen in source, kept so `@inheritdoc` can find it.
struct Known {
    name: String,
    params: Vec<Param>,
    returns: Vec<Param>,
    doc: Doc,
}

fn same_types(a: &[Param], b: &[Param]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.ty == y.ty)
}

/// The documentation of `own`, completed from the base function it inherits
/// from. Parameter names are matched by position.
fn inherit(own: &Doc, base: &Known, params: &[Param], returns: &[Param]) -> Doc {
    let mut d = base.doc.clone();
    d.inheritdoc = None;
    for (i, p) in base.params.iter().enumerate() {
        if let (Some(mine), Some(row)) = (
            params.get(i),
            d.params.iter_mut().find(|(n, _)| *n == p.name),
        ) {
            row.0.clone_from(&mine.name);
        }
    }
    for (i, p) in base.returns.iter().enumerate() {
        if let (Some(mine), Some(row)) = (returns.get(i), d.returns.get_mut(i))
            && !p.name.is_empty()
            && row.0 == p.name
        {
            row.0.clone_from(&mine.name);
        }
    }
    d.title = own.title.clone().or(d.title);
    d.notice = own.notice.clone().or(d.notice);
    d.dev = own.dev.clone().or(d.dev);
    d.custom.extend(own.custom.iter().cloned());
    d
}

fn from_source(src: &str) -> ApiResult<(Vec<Section>, Vec<String>)> {
    sol::check_source(src)?;
    let mut parsed = Vec::new();
    let mut known: BTreeMap<String, Vec<Known>> = BTreeMap::new();
    for item in sol::items(src)? {
        let Decl::Contract { kind, name, .. } = sol::decl(&item.header) else {
            continue;
        };
        let members = sol::items(item.body.as_deref().unwrap_or(""))?;
        for m in &members {
            if let (
                Decl::Function {
                    name: f,
                    kind,
                    params,
                    returns,
                    ..
                },
                Some(doc),
            ) = (sol::decl(&m.header), &m.doc)
                && kind == "function"
            {
                known.entry(name.clone()).or_default().push(Known {
                    name: f,
                    params,
                    returns,
                    doc: doc.clone(),
                });
            }
        }
        parsed.push((name, kind, item.doc, members));
    }
    if parsed.is_empty() {
        return Err(ApiError::new(
            &errors::INVALID_SOURCE,
            "No contract, interface or library found in the source.",
        )
        .with_field("source"));
    }
    let mut sections = Vec::new();
    let mut missing = Vec::new();
    for (name, kind, cdoc, members) in parsed {
        let mut s = Section {
            name: name.clone(),
            kind,
            ..Section::default()
        };
        if let Some(d) = &cdoc {
            s.title = d.title.clone();
            s.author = d.author.clone();
            s.notice = d.notice.clone();
            s.dev = d.dev.clone();
            s.custom.clone_from(&d.custom);
        }
        for m in members {
            let doc = m.doc.as_ref();
            match sol::decl(&m.header) {
                Decl::Function {
                    name: fname,
                    kind,
                    params,
                    returns,
                    visibility,
                    ..
                } => {
                    if kind == "function" && matches!(visibility.as_str(), "internal" | "private") {
                        continue;
                    }
                    let shown = if kind == "function" {
                        fname.clone()
                    } else {
                        kind.clone()
                    };
                    let resolved = doc.and_then(|d| {
                        let base = d.inheritdoc.as_ref()?;
                        let found = known
                            .get(base)?
                            .iter()
                            .find(|k| k.name == fname && same_types(&k.params, &params))?;
                        Some(inherit(d, found, &params, &returns))
                    });
                    let e = entry(
                        sig(&shown, &params),
                        resolved.as_ref().or(doc),
                        &params,
                        &returns,
                    );
                    if kind == "function" && !has_text(&e) {
                        missing.push(format!("{name}.{shown}"));
                    }
                    s.functions.push(e);
                }
                Decl::Event { name: n, params } => {
                    s.events.push(entry(sig(&n, &params), doc, &params, &[]))
                }
                Decl::Error { name: n, params } => {
                    s.errors.push(entry(sig(&n, &params), doc, &params, &[]))
                }
                Decl::Variable {
                    name: n,
                    visibility,
                    ty,
                } if visibility == "public" => {
                    let ret = [Param {
                        ty: ty.clone(),
                        name: String::new(),
                        indexed: false,
                    }];
                    let e = entry(format!("{n}: {ty}"), doc, &[], &ret);
                    if has_text(&e) {
                        s.variables.push(e);
                    }
                }
                _ => {}
            }
        }
        sections.push(s);
    }
    Ok((sections, missing))
}

fn obj<'a>(v: &'a Value, field: &str) -> ApiResult<&'a Map<String, Value>> {
    v.as_object().ok_or_else(|| {
        ApiError::new(&errors::INVALID_NATSPEC, "Expected a JSON object.").with_field(field)
    })
}

fn text(m: &Map<String, Value>, key: &str) -> Option<String> {
    m.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty())
}

fn str_map(v: Option<&Value>) -> BTreeMap<String, String> {
    v.and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// An entry of `methods`, `events` or `errors`: an object, or in `errors` a
/// list of objects (one per overload).
fn items_of(v: &Value) -> Vec<&Map<String, Value>> {
    match v {
        Value::Array(a) => a.iter().filter_map(Value::as_object).collect(),
        Value::Object(m) => vec![m],
        _ => vec![],
    }
}

fn merged(
    user: Option<&Map<String, Value>>,
    dev: Option<&Map<String, Value>>,
    group: &str,
) -> ApiResult<Vec<Entry>> {
    let mut keys: BTreeMap<String, DocPair> = BTreeMap::new();
    for (src, is_user) in [(user, true), (dev, false)] {
        let Some(g) = src.and_then(|m| m.get(group)) else {
            continue;
        };
        let g = obj(g, group)?;
        for (k, v) in g {
            let slot = keys.entry(k.clone()).or_default();
            let list = items_of(v);
            if is_user {
                slot.0.extend(list)
            } else {
                slot.1.extend(list)
            }
        }
    }
    Ok(keys
        .into_iter()
        .map(|(k, (u, d))| {
            let mut e = Entry {
                heading: k,
                ..Entry::default()
            };
            e.notice = u.iter().find_map(|m| text(m, "notice"));
            e.dev = d.iter().find_map(|m| text(m, "details"));
            for m in &d {
                for (n, t) in str_map(m.get("params")) {
                    e.params.push((n, String::new(), t));
                }
                for (n, t) in str_map(m.get("returns")) {
                    e.returns.push((n, String::new(), t));
                }
                if let Some(r) = text(m, "return") {
                    e.returns.push((String::new(), String::new(), r));
                }
            }
            e
        })
        .collect())
}

fn from_json(input: &NatspecInput) -> ApiResult<Section> {
    let user = input
        .userdoc
        .as_ref()
        .map(|v| obj(v, "userdoc"))
        .transpose()?;
    let dev = input
        .devdoc
        .as_ref()
        .map(|v| obj(v, "devdoc"))
        .transpose()?;
    let mut s = Section {
        name: input.name.clone().unwrap_or_else(|| "Contract".into()),
        kind: "contract".into(),
        title: dev.and_then(|m| text(m, "title")),
        author: dev.and_then(|m| text(m, "author")),
        notice: user.and_then(|m| text(m, "notice")),
        dev: dev.and_then(|m| text(m, "details")),
        ..Section::default()
    };
    s.functions = merged(user, dev, "methods")?;
    s.events = merged(user, dev, "events")?;
    s.errors = merged(user, dev, "errors")?;
    if let Some(vars) = dev.and_then(|m| m.get("stateVariables")) {
        for (k, v) in obj(vars, "devdoc.stateVariables")? {
            let mut e = Entry {
                heading: k.clone(),
                ..Entry::default()
            };
            if let Some(m) = v.as_object() {
                e.dev = text(m, "details");
                if let Some(r) = text(m, "return") {
                    e.returns.push((String::new(), String::new(), r));
                }
            }
            s.variables.push(e);
        }
    }
    Ok(s)
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn table(o: &mut String, label: &str, rows: &[(String, String, String)]) {
    if rows.is_empty() || rows.iter().all(|(_, _, d)| d.is_empty()) {
        return;
    }
    let typed = rows.iter().any(|(_, t, _)| !t.is_empty());
    if typed {
        let _ = writeln!(o, "| {label} | Type | Description |\n|---|---|---|");
    } else {
        let _ = writeln!(o, "| {label} | Description |\n|---|---|");
    }
    for (n, t, d) in rows {
        let name = if n.is_empty() {
            "-".to_string()
        } else {
            format!("`{}`", cell(n))
        };
        if typed {
            let _ = writeln!(o, "| {name} | `{}` | {} |", cell(t), cell(d));
        } else {
            let _ = writeln!(o, "| {name} | {} |", cell(d));
        }
    }
    o.push('\n');
}

fn render_entries(o: &mut String, title: &str, list: &[Entry]) {
    if list.is_empty() {
        return;
    }
    let _ = writeln!(o, "## {title}\n");
    for e in list {
        let _ = writeln!(o, "### `{}`\n", e.heading.replace('`', ""));
        if let Some(n) = &e.notice {
            let _ = writeln!(o, "{n}\n");
        }
        if let Some(d) = &e.dev {
            let _ = writeln!(o, "**Details.** {d}\n");
        }
        if let Some(i) = &e.inheritdoc {
            let _ = writeln!(
                o,
                "Documentation inherited from `{}`.\n",
                i.replace('`', "")
            );
        }
        for (k, v) in &e.custom {
            let _ = writeln!(o, "**{}.** {v}\n", k.replace('`', ""));
        }
        table(o, "Parameter", &e.params);
        table(o, "Returns", &e.returns);
    }
}

fn render(s: &Section) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "# {}\n", s.name);
    if s.kind != "contract" {
        let _ = writeln!(o, "_{}_\n", s.kind);
    }
    if let Some(t) = s.title.as_ref().filter(|t| **t != s.name) {
        let _ = writeln!(o, "**{t}**\n");
    }
    if let Some(a) = &s.author {
        let _ = writeln!(o, "Author: {a}\n");
    }
    if let Some(n) = &s.notice {
        let _ = writeln!(o, "{n}\n");
    }
    if let Some(d) = &s.dev {
        let _ = writeln!(o, "**Details.** {d}\n");
    }
    for (k, v) in &s.custom {
        let _ = writeln!(o, "**{}.** {v}\n", k.replace('`', ""));
    }
    render_entries(&mut o, "Functions", &s.functions);
    render_entries(&mut o, "Events", &s.events);
    render_entries(&mut o, "Errors", &s.errors);
    render_entries(&mut o, "State variables", &s.variables);
    o
}

pub fn docs(input: NatspecInput) -> ApiResult<NatspecOutput> {
    let (sections, undocumented) = match (&input.source, &input.userdoc, &input.devdoc) {
        (Some(src), None, None) => from_source(src)?,
        (None, None, None) => {
            return Err(ApiError::invalid(
                "source",
                "Send `source`, or `userdoc` and `devdoc`.",
            ));
        }
        (None, _, _) => (vec![from_json(&input)?], vec![]),
        _ => {
            return Err(ApiError::invalid(
                "source",
                "Send `source`, or `userdoc` and `devdoc`, not both.",
            ));
        }
    };
    let markdown = sections.iter().map(render).collect::<Vec<_>>().join("\n");
    let contracts: Vec<DocContract> = sections
        .iter()
        .map(|s| DocContract {
            name: s.name.clone(),
            functions: s.functions.len() as u32,
            events: s.events.len() as u32,
            errors: s.errors.len() as u32,
        })
        .collect();
    Ok(NatspecOutput {
        summary: format!(
            "{} contract{} documented, {} function{} without NatSpec.",
            contracts.len(),
            if contracts.len() == 1 { "" } else { "s" },
            undocumented.len(),
            if undocumented.len() == 1 { "" } else { "s" },
        ),
        markdown,
        contracts,
        undocumented,
    })
}

/// `evm.natspec.docs` 1.0.0.
pub fn docs_v1() -> Api {
    Api::builder::<NatspecInput, NatspecOutput>("evm.natspec.docs", "1.0.0")
        .summary("Turn NatSpec into Markdown docs")
        .description("Reads NatSpec from Solidity source (/// and /** */ comments with @title, @author, @notice, @dev, @param, @return, @inheritdoc and @custom tags) or from the userdoc and devdoc JSON of solc, and returns Markdown with a section per contract: functions, events, errors and public state variables, with parameter and return tables. For source it also lists public and external functions that have no NatSpec. Source is read by a tolerant scanner, not compiled.")
        .errors(&[&errors::INVALID_SOURCE, &errors::INVALID_NATSPEC])
        .vectors(include_str!("../../vectors/evm.natspec.docs.v1.json"))
        .handler(docs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(
        source: Option<&str>,
        user: Option<Value>,
        dev: Option<Value>,
    ) -> ApiResult<NatspecOutput> {
        docs(NatspecInput {
            source: source.map(Into::into),
            userdoc: user,
            devdoc: dev,
            name: None,
        })
    }

    #[test]
    fn input_modes_are_exclusive() {
        assert_eq!(run(None, None, None).unwrap_err().code(), "invalid_input");
        assert_eq!(
            run(Some("contract A {}"), Some(json!({})), None)
                .unwrap_err()
                .code(),
            "invalid_input"
        );
        assert_eq!(
            run(None, Some(json!([])), None).unwrap_err().code(),
            "evm.invalid_natspec"
        );
        assert_eq!(
            run(Some("nothing"), None, None).unwrap_err().code(),
            "evm.invalid_source"
        );
    }

    #[test]
    fn pipes_are_escaped_and_undocumented_listed() {
        let src = "/// @title T\ncontract A {\n /// @param x a | b\n function f(uint x) external {}\n function g() public {}\n function h() internal {}\n}";
        let out = run(Some(src), None, None).unwrap();
        assert!(out.markdown.contains("a \\| b"), "{}", out.markdown);
        assert_eq!(out.undocumented, ["A.g"]);
    }

    #[test]
    fn json_mode_merges_user_and_dev() {
        let out = run(
            None,
            Some(json!({"methods": {"f(uint256)": {"notice": "Does f."}}})),
            Some(json!({"title": "T", "methods": {"f(uint256)": {"details": "Careful.", "params": {"x": "the x"}, "returns": {"_0": "ok"}}}})),
        )
        .unwrap();
        assert!(out.markdown.contains("Does f.") && out.markdown.contains("Careful."));
        assert!(out.markdown.contains("| `x` | the x |"), "{}", out.markdown);
    }
}
