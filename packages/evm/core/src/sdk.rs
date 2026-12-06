//! `evm.abi.sdk`: a JSON ABI to a typed TypeScript client for viem. The output
//! is text only: it holds the ABI as a constant, a type for every function
//! input and output, event and error, and a `create<Name>` factory.

use crate::{abi, errors, jsonabi};
use alloy_json_abi::{Function, JsonAbi, Param, StateMutability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;
use std::collections::BTreeSet;
use std::fmt::Write;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// A single `.ts` file for viem 2.
    #[default]
    Typescript,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SdkInput {
    /// The contract ABI: a JSON array of fragments, an artifact object with an `abi` array, or either as a JSON string.
    pub abi: Value,
    /// Contract name for the generated identifiers: letters, digits and underscores, up to 64. Default `Contract`.
    #[serde(default)]
    pub name: Option<String>,
    /// Output language. Only `typescript` today.
    #[serde(default)]
    pub language: Language,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SdkOutput {
    pub language: Language,
    /// Suggested file name, for example `Erc20.ts`.
    pub file_name: String,
    /// The generated source.
    pub code: String,
    pub functions: u32,
    pub events: u32,
    pub errors: u32,
    pub summary: String,
}

const RESERVED: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "let",
    "static",
    "await",
    "async",
    "args",
    "options",
    "address",
    "abi",
    "wallet",
    "clients",
];

fn safe_name(name: &str, fallback: String, taken: &mut BTreeSet<String>) -> String {
    let mut n = if jsonabi::is_ident(name) && !RESERVED.contains(&name) {
        name.to_string()
    } else {
        fallback
    };
    while !taken.insert(n.clone()) {
        n.push('_');
    }
    n
}

fn pascal(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// TypeScript type of an ABI type, as viem returns and accepts it.
fn ts_type(ty: &str, components: &[Param]) -> String {
    if let Some(open) = ty.rfind('[')
        && ty.ends_with(']')
    {
        let inner = ts_type(&ty[..open], components);
        return if inner.contains(' ') || inner.contains('|') {
            format!("readonly ({inner})[]")
        } else {
            format!("readonly {inner}[]")
        };
    }
    if ty == "tuple" {
        return tuple_type(components);
    }
    if let Some(bits) = ty.strip_prefix("uint").or_else(|| ty.strip_prefix("int")) {
        let bits: u32 = bits.parse().unwrap_or(256);
        return if bits <= 48 { "number" } else { "bigint" }.into();
    }
    match ty {
        "address" => "Address",
        "bool" => "boolean",
        "string" => "string",
        _ => "Hex",
    }
    .into()
}

fn tuple_type(components: &[Param]) -> String {
    if !components.is_empty() && components.iter().all(|c| !c.name.is_empty()) {
        let fields: Vec<String> = components
            .iter()
            .map(|c| format!("{}: {}", prop(&c.name), ts_type(&c.ty, &c.components)))
            .collect();
        format!("{{ {} }}", fields.join("; "))
    } else {
        tuple_list(components)
    }
}

fn tuple_list(items: &[Param]) -> String {
    let list: Vec<String> = items
        .iter()
        .map(|c| ts_type(&c.ty, &c.components))
        .collect();
    format!("readonly [{}]", list.join(", "))
}

fn prop(name: &str) -> String {
    if jsonabi::is_ident(name) {
        name.to_string()
    } else {
        format!("{name:?}")
    }
}

/// Argument names of a parameter list: unique and usable as properties.
fn arg_names(params: &[Param]) -> Vec<String> {
    let mut taken = BTreeSet::new();
    params
        .iter()
        .enumerate()
        .map(|(i, p)| safe_name(&p.name, format!("arg{i}"), &mut taken))
        .collect()
}

fn args_type(params: &[Param]) -> String {
    let names = arg_names(params);
    let fields: Vec<String> = params
        .iter()
        .zip(&names)
        .map(|(p, n)| format!("{n}: {}", ts_type(&p.ty, &p.components)))
        .collect();
    format!("{{ {} }}", fields.join("; "))
}

fn fn_result(outs: &[Param]) -> String {
    match outs {
        [one] => ts_type(&one.ty, &one.components),
        many => tuple_list(many),
    }
}

fn is_read(f: &Function) -> bool {
    matches!(
        f.state_mutability,
        StateMutability::View | StateMutability::Pure
    )
}

fn all_functions(abi: &JsonAbi) -> Vec<&Function> {
    abi.functions.values().flatten().collect()
}

fn event_params(e: &alloy_json_abi::Event) -> Vec<Param> {
    e.inputs
        .iter()
        .map(|i| Param {
            ty: i.ty.clone(),
            name: i.name.clone(),
            components: i.components.clone(),
            internal_type: None,
        })
        .collect()
}

fn method(contract: &str, f: &Function, m: &str, read: bool) -> String {
    let p = pascal(m);
    let names = arg_names(&f.inputs);
    let has_args = !f.inputs.is_empty();
    let arg_list = if has_args {
        format!("args: {contract}{p}Args")
    } else {
        String::new()
    };
    let call_args = if has_args {
        let list: Vec<String> = names.iter().map(|n| format!("args.{n}")).collect();
        format!("[{}]", list.join(", "))
    } else {
        "[]".into()
    };
    let ret = if f.outputs.is_empty() {
        "void".to_string()
    } else {
        format!("{contract}{p}Result")
    };
    let fname = format!("{:?}", f.name);
    if read {
        format!(
            "      {m}: async ({arg_list}): Promise<{ret}> =>\n        (await clients.public.readContract({{ address, abi, functionName: {fname}, args: {call_args} }} as never)) as {ret},\n"
        )
    } else {
        let sep = if has_args { ", " } else { "" };
        format!(
            "      {m}: async ({arg_list}{sep}options: {contract}WriteOptions = {{}}): Promise<Hex> =>\n        wallet().writeContract({{ address, abi, functionName: {fname}, args: {call_args}, ...options }} as never),\n"
        )
    }
}

/// Generate the TypeScript client for `name` (already a safe identifier).
pub fn generate(name: &str, parsed: &JsonAbi) -> ApiResult<String> {
    let mut o = String::new();
    let const_name = format!("{}{}Abi", name[..1].to_lowercase(), &name[1..]);
    let funcs = all_functions(parsed);
    o.push_str("// Generated by Snapfzz evm.abi.sdk. Do not edit by hand.\n");
    o.push_str(
        "import type { Account, Address, Chain, Hex, PublicClient, WalletClient } from \"viem\";\n\n",
    );
    let value =
        serde_json::to_value(parsed).map_err(|e| ApiError::internal(format!("abi: {e}")))?;
    let items = serde_json::to_string_pretty(&value)
        .map_err(|e| ApiError::internal(format!("abi: {e}")))?;
    let _ = writeln!(o, "export const {const_name} = {items} as const;\n");

    let mut taken = BTreeSet::new();
    let methods: Vec<String> = funcs
        .iter()
        .enumerate()
        .map(|(i, f)| safe_name(&f.name, format!("fn{i}"), &mut taken))
        .collect();
    for (f, m) in funcs.iter().zip(&methods) {
        let p = pascal(m);
        if !f.inputs.is_empty() {
            let _ = writeln!(o, "export type {name}{p}Args = {};", args_type(&f.inputs));
        }
        if !f.outputs.is_empty() {
            let _ = writeln!(
                o,
                "export type {name}{p}Result = {};",
                fn_result(&f.outputs)
            );
        }
    }
    let mut seen = BTreeSet::new();
    let events: Vec<(String, &alloy_json_abi::Event)> = parsed
        .events
        .values()
        .flatten()
        .map(|e| (safe_name(&e.name, "Event".into(), &mut seen), e))
        .collect();
    for (n, e) in &events {
        let _ = writeln!(
            o,
            "export type {name}{}Event = {};",
            pascal(n),
            args_type(&event_params(e))
        );
    }
    let mut seen = BTreeSet::new();
    let errs: Vec<(String, &alloy_json_abi::Error)> = parsed
        .errors
        .values()
        .flatten()
        .map(|e| (safe_name(&e.name, "Error".into(), &mut seen), e))
        .collect();
    for (n, e) in &errs {
        let _ = writeln!(
            o,
            "export type {name}{}Error = {};",
            pascal(n),
            args_type(&e.inputs)
        );
    }

    let _ = writeln!(
        o,
        "\nexport interface {name}Clients {{\n  public: PublicClient;\n  wallet?: WalletClient;\n}}\n"
    );
    let _ = writeln!(
        o,
        "export interface {name}WriteOptions {{\n  account?: Account | Address;\n  chain?: Chain | null;\n  value?: bigint;\n  gas?: bigint;\n}}\n"
    );
    let _ = writeln!(
        o,
        "export function create{name}(address: Address, clients: {name}Clients) {{"
    );
    o.push_str("  const wallet = () => {\n    if (!clients.wallet) throw new Error(\"A wallet client is needed to send transactions.\");\n    return clients.wallet;\n  };\n");
    let _ = writeln!(o, "  const abi = {const_name};");
    o.push_str("  return {\n    address,\n    abi,\n    read: {\n");
    for (f, m) in funcs.iter().zip(&methods).filter(|(f, _)| is_read(f)) {
        o.push_str(&method(name, f, m, true));
    }
    o.push_str("    },\n    write: {\n");
    for (f, m) in funcs.iter().zip(&methods).filter(|(f, _)| !is_read(f)) {
        o.push_str(&method(name, f, m, false));
    }
    o.push_str("    },\n    events: {\n");
    for (n, e) in &events {
        let _ = writeln!(
            o,
            "      {n}: {{ name: {:?}, topic: {:?} }},",
            e.name,
            e.selector().to_string()
        );
    }
    o.push_str("    },\n    errors: {\n");
    for (n, e) in &errs {
        let _ = writeln!(
            o,
            "      {n}: {{ name: {:?}, selector: {:?} }},",
            e.name,
            e.selector().to_string()
        );
    }
    o.push_str("    },\n  };\n}\n");
    Ok(o)
}

pub fn sdk(input: SdkInput) -> ApiResult<SdkOutput> {
    let name = input.name.as_deref().unwrap_or("Contract");
    if !jsonabi::is_ident(name) || name.contains('$') || name.len() > 64 {
        return Err(ApiError::invalid(
            "name",
            "A name is 1 to 64 letters, digits or underscores and does not start with a digit.",
        ));
    }
    let parsed = jsonabi::parse("abi", &input.abi)?;
    for f in all_functions(&parsed) {
        for p in f.inputs.iter().chain(&f.outputs) {
            abi::check_type_text("abi", &p.ty)?;
        }
    }
    let name = pascal(name);
    let code = generate(&name, &parsed)?;
    let funcs = all_functions(&parsed).len();
    let events = parsed.events.values().map(Vec::len).sum::<usize>();
    let errs = parsed.errors.values().map(Vec::len).sum::<usize>();
    Ok(SdkOutput {
        language: input.language,
        file_name: format!("{name}.ts"),
        summary: format!(
            "TypeScript client for {name}: {funcs} functions, {events} events, {errs} errors."
        ),
        code,
        functions: funcs as u32,
        events: events as u32,
        errors: errs as u32,
    })
}

/// `evm.abi.sdk` 1.0.0.
pub fn sdk_v1() -> Api {
    Api::builder::<SdkInput, SdkOutput>("evm.abi.sdk", "1.0.0")
        .summary("Turn an ABI into a typed TypeScript client")
        .description("Reads a JSON ABI and writes one TypeScript file for viem 2: the ABI as a constant, a type for the arguments and result of every function, the arguments of every event and error, and a create<Name> factory with typed read and write methods, event topics and error selectors. Integers up to 48 bits are number, larger ones bigint, as viem returns them. The output is text: nothing is compiled or sent.")
        .errors(&[&errors::INVALID_ABI, &errors::TYPE_TOO_COMPLEX])
        .vectors(include_str!("../../vectors/evm.abi.sdk.v1.json"))
        .handler(sdk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_types() {
        assert_eq!(ts_type("uint8", &[]), "number");
        assert_eq!(ts_type("uint256[]", &[]), "readonly bigint[]");
        assert_eq!(
            ts_type("address[2][]", &[]),
            "readonly (readonly Address[])[]"
        );
        assert_eq!(ts_type("bytes32", &[]), "Hex");
    }

    fn run(abi: Value, name: Option<&str>) -> ApiResult<SdkOutput> {
        sdk(SdkInput {
            abi,
            name: name.map(Into::into),
            language: Language::Typescript,
        })
    }

    #[test]
    fn rejects_bad_name_and_abi() {
        assert_eq!(run(json!([]), None).unwrap_err().code(), "evm.invalid_abi");
        assert_eq!(run(json!(5), None).unwrap_err().code(), "evm.invalid_abi");
        let abi = json!([{"type":"event","name":"E","inputs":[],"anonymous":false}]);
        assert_eq!(run(abi, Some("1x")).unwrap_err().code(), "invalid_input");
    }

    #[test]
    fn overloads_and_odd_names_stay_unique() {
        let abi = json!([
            {"type":"function","name":"f","inputs":[{"name":"","type":"uint8"}],"outputs":[],"stateMutability":"nonpayable"},
            {"type":"function","name":"f","inputs":[{"name":"class","type":"address"},{"name":"class","type":"bool"}],"outputs":[],"stateMutability":"nonpayable"}
        ]);
        let out = run(abi, Some("t")).unwrap();
        assert!(out.code.contains("TFArgs = { arg0: number }"));
        assert!(
            out.code
                .contains("TF_Args = { arg0: Address; arg1: boolean }")
        );
    }
}
