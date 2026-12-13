//! `evm.contract.diagram`: Solidity source or a JSON ABI to Mermaid text.
//! Source gives a class diagram (inheritance, functions, events, errors, state
//! variables) and a call graph between functions. An ABI gives the class
//! diagram of its public surface.

use crate::sol::{self, Decl, Param};
use crate::{errors, jsonabi};
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::Api;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiagramInput {
    /// Solidity source text, up to 512 KiB. Send this or `abi`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// JSON ABI: an array of fragments, an artifact object with an `abi` array, or either as a JSON string. Send this or `source`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abi: Option<Value>,
    /// Class name for an ABI. Default `Contract`. Ignored for source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Show functions, events, errors and state variables. Default true. False draws only the classes and their inheritance.
    #[serde(default = "yes")]
    pub members: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ContractInfo {
    pub name: String,
    /// `contract`, `interface` or `library`.
    pub kind: String,
    pub is_abstract: bool,
    /// Direct base contracts and interfaces, as written.
    pub bases: Vec<String>,
    pub functions: u32,
    pub events: u32,
    pub errors: u32,
    pub variables: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DiagramOutput {
    /// Mermaid `classDiagram` text.
    pub class_diagram: String,
    /// Mermaid `flowchart` of calls between functions of the same contract family. Only for source, and only when a function calls another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call_graph: Option<String>,
    pub contracts: Vec<ContractInfo>,
    pub summary: String,
}

#[derive(Debug, Clone)]
struct Func {
    name: String,
    params: Vec<Param>,
    returns: Vec<Param>,
    visibility: String,
    calls: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
struct Contract {
    info: ContractInfo,
    funcs: Vec<Func>,
    events: Vec<(String, Vec<Param>)>,
    errors: Vec<(String, Vec<Param>)>,
    vars: Vec<(String, String, String)>,
}

impl Contract {
    fn info(&self) -> &ContractInfo {
        &self.info
    }

    fn count(&mut self) {
        self.info.functions = self.funcs.len() as u32;
        self.info.events = self.events.len() as u32;
        self.info.errors = self.errors.len() as u32;
        self.info.variables = self.vars.len() as u32;
    }
}

fn mark(visibility: &str) -> char {
    match visibility {
        "private" => '-',
        "internal" => '#',
        _ => '+',
    }
}

/// Mermaid member text allows few characters; keep letters, digits and a
/// handful of punctuation, and write `=>` as `to`.
fn clean(s: &str) -> String {
    s.replace("=>", "to")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " _,()[].$".contains(*c))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn plist(ps: &[Param]) -> String {
    let items: Vec<String> = ps
        .iter()
        .map(|p| {
            let mut t = clean(&p.ty);
            if p.indexed {
                t.push_str(" indexed");
            }
            if !p.name.is_empty() {
                t.push(' ');
                t.push_str(&clean(&p.name));
            }
            t
        })
        .collect();
    items.join(", ")
}

fn call_names(body: &str) -> BTreeSet<String> {
    let code = sol::code_only(body);
    let chars: Vec<char> = code.chars().collect();
    let mut out = BTreeSet::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_alphabetic() || chars[i] == '_' || chars[i] == '$' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || "_$".contains(chars[i])) {
                i += 1;
            }
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let before = chars[..start].iter().rev().find(|c| !c.is_whitespace());
            if chars.get(j) == Some(&'(') && before != Some(&'.') {
                out.insert(chars[start..i].iter().collect());
            }
        } else {
            i += 1;
        }
    }
    out
}

fn from_source(src: &str) -> ApiResult<Vec<Contract>> {
    sol::check_source(src)?;
    let mut out = Vec::new();
    for item in sol::items(src)? {
        let Decl::Contract {
            kind,
            name,
            is_abstract,
            bases,
        } = sol::decl(&item.header)
        else {
            continue;
        };
        let mut c = Contract {
            info: ContractInfo {
                name,
                kind,
                is_abstract,
                bases,
                ..ContractInfo::default()
            },
            ..Contract::default()
        };
        if let Some(body) = &item.body {
            for m in sol::items(body)? {
                match sol::decl(&m.header) {
                    Decl::Function {
                        name,
                        kind,
                        params,
                        returns,
                        visibility,
                        ..
                    } => {
                        let name = if kind == "function" { name } else { kind };
                        let visibility = if visibility.is_empty() {
                            "public".into()
                        } else {
                            visibility
                        };
                        let calls = m.body.as_deref().map(call_names).unwrap_or_default();
                        c.funcs.push(Func {
                            name,
                            params,
                            returns,
                            visibility,
                            calls,
                        });
                    }
                    Decl::Event { name, params } => c.events.push((name, params)),
                    Decl::Error { name, params } => c.errors.push((name, params)),
                    Decl::Variable {
                        ty,
                        name,
                        visibility,
                    } => c.vars.push((visibility, ty, name)),
                    _ => {}
                }
            }
        }
        c.count();
        out.push(c);
    }
    if out.is_empty() {
        return Err(ApiError::new(
            &errors::INVALID_SOURCE,
            "No contract, interface or library found in the source.",
        )
        .with_field("source"));
    }
    Ok(out)
}

fn from_abi(abi: &Value, name: Option<&str>) -> ApiResult<Vec<Contract>> {
    let name = name.unwrap_or("Contract");
    if !jsonabi::is_ident(name) || name.contains('$') || name.len() > 64 {
        return Err(ApiError::invalid(
            "name",
            "A name is 1 to 64 letters, digits or underscores and does not start with a digit.",
        ));
    }
    let parsed = jsonabi::parse("abi", abi)?;
    let mut c = Contract {
        info: ContractInfo {
            name: name.into(),
            kind: "contract".into(),
            ..ContractInfo::default()
        },
        ..Contract::default()
    };
    if let Some(k) = &parsed.constructor {
        c.funcs.push(Func {
            name: "constructor".into(),
            params: k.inputs.iter().map(abi_param).collect(),
            returns: vec![],
            visibility: "public".into(),
            calls: BTreeSet::new(),
        });
    }
    for f in parsed.functions.values().flatten() {
        c.funcs.push(Func {
            name: f.name.clone(),
            params: f.inputs.iter().map(abi_param).collect(),
            returns: f.outputs.iter().map(abi_param).collect(),
            visibility: "public".into(),
            calls: BTreeSet::new(),
        });
    }
    for (kind, present) in [
        ("receive", parsed.receive.is_some()),
        ("fallback", parsed.fallback.is_some()),
    ] {
        if present {
            c.funcs.push(Func {
                name: kind.into(),
                params: vec![],
                returns: vec![],
                visibility: "external".into(),
                calls: BTreeSet::new(),
            });
        }
    }
    for e in parsed.events.values().flatten() {
        let ps = e
            .inputs
            .iter()
            .map(|i| Param {
                ty: i.selector_type().into_owned(),
                name: i.name.clone(),
                indexed: i.indexed,
            })
            .collect();
        c.events.push((e.name.clone(), ps));
    }
    for e in parsed.errors.values().flatten() {
        c.errors
            .push((e.name.clone(), e.inputs.iter().map(abi_param).collect()));
    }
    c.count();
    Ok(vec![c])
}

fn abi_param(p: &alloy_json_abi::Param) -> Param {
    Param {
        ty: p.selector_type().into_owned(),
        name: p.name.clone(),
        indexed: false,
    }
}

fn class_diagram(cs: &[Contract], members: bool) -> String {
    let kinds: BTreeMap<&str, &str> = cs
        .iter()
        .map(|c| (c.info().name.as_str(), c.info().kind.as_str()))
        .collect();
    let mut o = String::from("classDiagram\n");
    for c in cs {
        let i = c.info();
        let _ = writeln!(o, "  class {} {{", clean(&i.name));
        let note = match (i.kind.as_str(), i.is_abstract) {
            ("interface", _) => Some("interface"),
            ("library", _) => Some("library"),
            (_, true) => Some("abstract"),
            _ => None,
        };
        if let Some(n) = note {
            let _ = writeln!(o, "    <<{n}>>");
        }
        if members {
            for (vis, ty, name) in &c.vars {
                let _ = writeln!(
                    o,
                    "    {}{} {}",
                    mark(vis),
                    clean(&ty.replace(['(', ')'], " ")),
                    clean(name)
                );
            }
            for f in &c.funcs {
                let ret = plist(
                    &f.returns
                        .iter()
                        .map(|p| Param {
                            name: String::new(),
                            ..p.clone()
                        })
                        .collect::<Vec<_>>(),
                );
                let _ = write!(
                    o,
                    "    {}{}({})",
                    mark(&f.visibility),
                    clean(&f.name),
                    plist(&f.params)
                );
                if !ret.is_empty() {
                    let _ = write!(o, " {ret}");
                }
                o.push('\n');
            }
            for (n, ps) in &c.events {
                let _ = writeln!(o, "    +{}({}) event", clean(n), plist(ps));
            }
            for (n, ps) in &c.errors {
                let _ = writeln!(o, "    +{}({}) error", clean(n), plist(ps));
            }
        }
        o.push_str("  }\n");
    }
    for c in cs {
        let i = c.info();
        for b in &i.bases {
            let arrow = if kinds.get(b.as_str()) == Some(&"interface") {
                "<|.."
            } else {
                "<|--"
            };
            let _ = writeln!(o, "  {} {arrow} {}", clean(b), clean(&i.name));
        }
    }
    o
}

/// Names of functions a contract can call by bare name: its own and those of
/// every base found in the source.
fn reachable<'a>(cs: &'a [Contract], c: &'a Contract) -> BTreeMap<&'a str, &'a str> {
    let by_name: BTreeMap<&str, &Contract> =
        cs.iter().map(|c| (c.info().name.as_str(), c)).collect();
    let mut map = BTreeMap::new();
    let mut stack = vec![c];
    let mut seen = BTreeSet::new();
    while let Some(cur) = stack.pop() {
        if !seen.insert(cur.info().name.as_str()) {
            continue;
        }
        for f in &cur.funcs {
            map.entry(f.name.as_str())
                .or_insert(cur.info().name.as_str());
        }
        for b in &cur.info().bases {
            if let Some(base) = by_name.get(b.as_str()) {
                stack.push(base);
            }
        }
    }
    map
}

fn call_graph(cs: &[Contract]) -> Option<String> {
    let mut edges: BTreeSet<(String, String)> = BTreeSet::new();
    let mut nodes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for c in cs {
        let reach = reachable(cs, c);
        let me = c.info().name.as_str();
        for f in &c.funcs {
            for callee in &f.calls {
                if let Some(owner) = reach.get(callee.as_str()) {
                    if *owner == me && *callee == f.name {
                        continue;
                    }
                    nodes.entry(me.into()).or_default().insert(f.name.clone());
                    nodes
                        .entry((*owner).into())
                        .or_default()
                        .insert(callee.clone());
                    edges.insert((format!("{me}_{}", f.name), format!("{owner}_{callee}")));
                }
            }
        }
    }
    if edges.is_empty() {
        return None;
    }
    let mut o = String::from("flowchart LR\n");
    for (contract, fns) in &nodes {
        let _ = writeln!(o, "  subgraph {}", clean(contract));
        for f in fns {
            let _ = writeln!(o, "    {}_{}[\"{}\"]", clean(contract), clean(f), clean(f));
        }
        o.push_str("  end\n");
    }
    for (a, b) in edges {
        let _ = writeln!(o, "  {} --> {}", clean(&a), clean(&b));
    }
    Some(o)
}

pub fn diagram(input: DiagramInput) -> ApiResult<DiagramOutput> {
    let cs = match (&input.source, &input.abi) {
        (Some(s), None) => from_source(s)?,
        (None, Some(a)) => from_abi(a, input.name.as_deref())?,
        _ => {
            return Err(ApiError::invalid(
                "source",
                "Send exactly one of `source` or `abi`.",
            ));
        }
    };
    let graph = if input.source.is_some() {
        call_graph(&cs)
    } else {
        None
    };
    let infos: Vec<ContractInfo> = cs.iter().map(|c| c.info().clone()).collect();
    let summary = format!(
        "{} contract{}: {} functions, {} events, {} errors.",
        infos.len(),
        if infos.len() == 1 { "" } else { "s" },
        infos.iter().map(|i| i.functions).sum::<u32>(),
        infos.iter().map(|i| i.events).sum::<u32>(),
        infos.iter().map(|i| i.errors).sum::<u32>(),
    );
    Ok(DiagramOutput {
        class_diagram: class_diagram(&cs, input.members),
        call_graph: graph,
        contracts: infos,
        summary,
    })
}

/// `evm.contract.diagram` 1.0.0.
pub fn diagram_v1() -> Api {
    Api::builder::<DiagramInput, DiagramOutput>("evm.contract.diagram", "1.0.0")
        .summary("Draw a contract as a Mermaid diagram")
        .description("Reads Solidity source or a JSON ABI and returns Mermaid text. Source gives a classDiagram with inheritance (interfaces drawn as realizations), functions, events, errors and state variables, and a flowchart of calls between functions of a contract and its bases found in the same source. An ABI gives the classDiagram of its public surface. Source is read by a tolerant scanner, not compiled: it does not resolve imports or check types.")
        .errors(&[&errors::INVALID_SOURCE, &errors::INVALID_ABI])
        .vectors(include_str!("../../vectors/evm.contract.diagram.v1.json"))
        .handler(diagram)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(s: &str) -> ApiResult<DiagramOutput> {
        diagram(DiagramInput {
            source: Some(s.into()),
            abi: None,
            name: None,
            members: true,
        })
    }

    #[test]
    fn needs_one_input() {
        let e = diagram(DiagramInput {
            source: None,
            abi: None,
            name: None,
            members: true,
        });
        assert_eq!(e.unwrap_err().code(), "invalid_input");
        assert_eq!(
            src("pragma solidity ^0.8.0;").unwrap_err().code(),
            "evm.invalid_source"
        );
        assert_eq!(
            src("contract A {").unwrap_err().code(),
            "evm.invalid_source"
        );
    }

    #[test]
    fn call_graph_follows_bases_and_skips_member_calls() {
        let out = src("contract A { function f() internal {} } contract B is A { function g() external { f(); x.f(); g(); } }").unwrap();
        let g = out.call_graph.unwrap();
        assert!(g.contains("B_g --> A_f"), "{g}");
        assert!(!g.contains("B_g --> B_g"));
    }

    #[test]
    fn mapping_types_are_cleaned() {
        let out = src("contract A { mapping(address => uint256) public bal; }").unwrap();
        assert!(
            out.class_diagram
                .contains("+mapping address to uint256 bal"),
            "{}",
            out.class_diagram
        );
    }
}
