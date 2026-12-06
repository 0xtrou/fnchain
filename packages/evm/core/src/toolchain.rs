//! The compiler side shared by `evm.source.compile` and `evm.source.verify`: validate a
//! compile request, build the compiler's standard JSON, run it in the toolchain
//! container (`toolchain.compile`) and read the answer.
//!
//! The container is the only place a compiler runs. This module is pure: it
//! only builds JSON and reads JSON, so golden vectors replay recorded container
//! answers without Docker.

use crate::{bytecode, errors, util};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Ctx;
use std::collections::BTreeMap;

/// The pinned compilers, one file shared with the container image.
const MANIFEST: &str = include_str!("../../containers/toolchain/compilers.json");

/// Name of the tool in `Ctx::tool`.
pub const TOOL: &str = "toolchain.compile";

pub const MAX_FILES: usize = 64;
pub const MAX_SOURCE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Solidity,
    Vyper,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Language::Solidity => "solidity",
            Language::Vyper => "vyper",
        }
    }
}

/// Compiler versions in the image for a language, newest first.
pub fn supported(language: Language) -> Vec<String> {
    let m: Value = serde_json::from_str(MANIFEST).unwrap_or(Value::Null);
    m["compilers"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| c["language"] == language.as_str())
                .filter_map(|c| c["version"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Optimizer {
    /// Turn the Solidity optimizer on.
    #[serde(default)]
    pub enabled: bool,
    /// Optimizer runs. Default 200.
    #[serde(default)]
    pub runs: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Solidity optimizer. Default: off.
    #[serde(default)]
    pub optimizer: Option<Optimizer>,
    /// EVM version, for example `paris` or `cancun`. Default: the compiler's.
    #[serde(default)]
    pub evm_version: Option<String>,
    /// Compile through the Yul IR pipeline (Solidity).
    #[serde(default)]
    pub via_ir: Option<bool>,
    /// Import remappings such as `@oz/=lib/oz/` (Solidity).
    #[serde(default)]
    pub remappings: Vec<String>,
    /// Library addresses: `{ "path.sol": { "LibName": "0x…" } }` (Solidity).
    #[serde(default)]
    pub libraries: BTreeMap<String, BTreeMap<String, String>>,
    /// `ipfs`, `bzzr1` or `none`: the hash written in the metadata trailer (Solidity).
    #[serde(default)]
    pub metadata_hash: Option<String>,
    /// Vyper optimization mode: `gas`, `codesize` or `none`.
    #[serde(default)]
    pub optimize: Option<String>,
}

/// A request to compile: shared by `evm.source.compile` and `evm.source.verify`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Job {
    #[serde(default)]
    pub language: Language,
    /// Exact compiler version, for example `0.8.28`. The versions in the image are listed in the error `evm.unsupported_compiler`.
    pub compiler_version: String,
    /// File path to file content. Imports must resolve inside this map.
    pub sources: BTreeMap<String, String>,
    #[serde(default)]
    pub settings: Settings,
}

fn bad(field: &str, message: impl Into<String>) -> ApiError {
    ApiError::invalid(field, message)
}

impl Job {
    /// Check everything the container does not, so a bad request fails fast and free of compute.
    pub fn check(&self) -> ApiResult<()> {
        if self.sources.is_empty() || self.sources.len() > MAX_FILES {
            return Err(bad(
                "sources",
                format!("Send between 1 and {MAX_FILES} source files."),
            ));
        }
        let bytes: usize = self.sources.values().map(String::len).sum();
        if bytes > MAX_SOURCE_BYTES {
            return Err(bad("sources", "Sources are larger than 1 MiB in total."));
        }
        for path in self.sources.keys() {
            if path.is_empty() || path.starts_with('/') || path.contains("..") || path.len() > 256 {
                return Err(bad(
                    "sources",
                    format!("`{path}` is not a relative file path without `..`."),
                ));
            }
        }
        let known = supported(self.language);
        if !known.contains(&self.compiler_version) {
            return Err(ApiError::new(
                &errors::UNSUPPORTED_COMPILER,
                format!(
                    "{} {} is not available. Available: {}.",
                    self.language.as_str(),
                    self.compiler_version,
                    known.join(", ")
                ),
            )
            .with_field("compiler_version")
            .with("supported", known));
        }
        let s = &self.settings;
        if self.language == Language::Vyper
            && (s.optimizer.is_some()
                || s.via_ir.is_some()
                || !s.remappings.is_empty()
                || !s.libraries.is_empty()
                || s.metadata_hash.is_some())
        {
            return Err(bad(
                "settings",
                "optimizer, via_ir, remappings, libraries and metadata_hash are Solidity settings. Vyper uses `optimize`.",
            ));
        }
        if self.language == Language::Solidity && s.optimize.is_some() {
            return Err(bad("settings.optimize", "`optimize` is a Vyper setting."));
        }
        if let Some(h) = &s.metadata_hash
            && !["ipfs", "bzzr1", "none"].contains(&h.as_str())
        {
            return Err(bad("settings.metadata_hash", "Use ipfs, bzzr1 or none."));
        }
        if let Some(o) = &s.optimize
            && !["gas", "codesize", "none"].contains(&o.as_str())
        {
            return Err(bad("settings.optimize", "Use gas, codesize or none."));
        }
        if let Some(v) = &s.evm_version
            && (v.is_empty() || v.len() > 32 || !v.chars().all(|c| c.is_ascii_alphanumeric()))
        {
            return Err(bad("settings.evm_version", "Send a name such as `paris`."));
        }
        for (file, libs) in &s.libraries {
            for (lib, addr) in libs {
                util::address(&format!("settings.libraries.{file}.{lib}"), addr)?;
            }
        }
        Ok(())
    }

    /// The compiler's standard JSON input. The output selection is fixed: the
    /// APIs read the ABI, both bytecodes, references, storage layout and selectors.
    pub fn standard_json(&self) -> Value {
        let sources: Map<String, Value> = self
            .sources
            .iter()
            .map(|(k, v)| (k.clone(), json!({ "content": v })))
            .collect();
        let s = &self.settings;
        match self.language {
            Language::Solidity => {
                let mut settings = json!({
                    "optimizer": {
                        "enabled": s.optimizer.as_ref().is_some_and(|o| o.enabled),
                        "runs": s.optimizer.as_ref().and_then(|o| o.runs).unwrap_or(200),
                    },
                    "outputSelection": { "*": { "*": [
                        "abi",
                        "evm.bytecode.object",
                        "evm.bytecode.linkReferences",
                        "evm.deployedBytecode.object",
                        "evm.deployedBytecode.immutableReferences",
                        "evm.deployedBytecode.linkReferences",
                        "evm.methodIdentifiers",
                        "storageLayout"
                    ] } },
                });
                let o = settings.as_object_mut().expect("object literal");
                if let Some(v) = &s.evm_version {
                    o.insert("evmVersion".into(), json!(v));
                }
                if let Some(v) = s.via_ir {
                    o.insert("viaIR".into(), json!(v));
                }
                if !s.remappings.is_empty() {
                    o.insert("remappings".into(), json!(s.remappings));
                }
                if !s.libraries.is_empty() {
                    o.insert("libraries".into(), json!(s.libraries));
                }
                if let Some(h) = &s.metadata_hash {
                    o.insert("metadata".into(), json!({ "bytecodeHash": h }));
                }
                json!({ "language": "Solidity", "sources": sources, "settings": settings })
            }
            Language::Vyper => {
                let mut settings = json!({
                    "outputSelection": { "*": [
                        "abi",
                        "evm.bytecode.object",
                        "evm.deployedBytecode.object",
                        "evm.methodIdentifiers"
                    ] },
                });
                let o = settings.as_object_mut().expect("object literal");
                if let Some(v) = &s.evm_version {
                    o.insert("evmVersion".into(), json!(v));
                }
                if let Some(v) = &s.optimize {
                    o.insert("optimize".into(), json!(v));
                }
                json!({ "language": "Vyper", "sources": sources, "settings": settings })
            }
        }
    }
}

/// A byte range inside bytecode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Range {
    pub start: usize,
    pub length: usize,
}

/// One compiled contract.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Compiled {
    /// Source file the contract is declared in.
    pub source: String,
    pub name: String,
    pub abi: Value,
    /// Creation bytecode, 0x hex. Library placeholders are zero bytes unless `settings.libraries` linked them.
    pub bytecode: String,
    /// Runtime bytecode, 0x hex: what the chain stores.
    pub deployed_bytecode: String,
    /// Function signature to selector, for example `transfer(address,uint256)` to `a9059cbb`.
    pub method_identifiers: BTreeMap<String, String>,
    /// solc `storageLayout`; absent for Vyper.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_layout: Option<Value>,
    /// Immutable variable id to the places in the runtime bytecode that hold it.
    pub immutable_references: BTreeMap<String, Vec<Range>>,
    /// Library `path:Name` to the places in the runtime bytecode that hold its address.
    pub link_references: BTreeMap<String, Vec<Range>>,
    /// The CBOR metadata trailer of the runtime bytecode, decoded; absent if there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompilerInfo {
    pub language: String,
    pub version: String,
    /// Version with the build commit, for example `0.8.28+commit.7893614a`.
    pub long_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Diagnostic {
    /// `warning` or `info`.
    pub severity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub message: String,
    /// `file:start-end` in bytes, when the compiler gave a location.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// The result of one successful compile.
#[derive(Debug, Clone)]
pub struct Compilation {
    pub compiler: CompilerInfo,
    pub contracts: Vec<Compiled>,
    pub diagnostics: Vec<Diagnostic>,
}

fn diagnostic(e: &Value) -> Diagnostic {
    let location = e.get("sourceLocation").and_then(|l| {
        Some(format!(
            "{}:{}-{}",
            l.get("file")?.as_str()?,
            l.get("start")?,
            l.get("end")?
        ))
    });
    Diagnostic {
        severity: e["severity"].as_str().unwrap_or("warning").to_string(),
        code: e
            .get("errorCode")
            .and_then(Value::as_str)
            .map(str::to_owned),
        message: e
            .get("formattedMessage")
            .or_else(|| e.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string(),
        location,
    }
}

fn range_list(list: &Value) -> Vec<Range> {
    list.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|r| {
                    Some(Range {
                        start: r.get("start")?.as_u64()? as usize,
                        length: r.get("length")?.as_u64()? as usize,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Immutable references: `{ "<ast id>": [ { start, length } ] }`.
fn ranges(v: Option<&Value>) -> BTreeMap<String, Vec<Range>> {
    v.and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, l)| (k.clone(), range_list(l))).collect())
        .unwrap_or_default()
}

/// Library references are nested one level deeper: `{ "path.sol": { "Lib": [..] } }`.
fn link_ranges(v: Option<&Value>) -> BTreeMap<String, Vec<Range>> {
    let mut out = BTreeMap::new();
    for (file, libs) in v.and_then(Value::as_object).into_iter().flatten() {
        for (lib, list) in libs.as_object().into_iter().flatten() {
            let r = range_list(list);
            if !r.is_empty() {
                out.insert(format!("{file}:{lib}"), r);
            }
        }
    }
    out
}

/// Hex of a compiler `object` field with a `0x` prefix; empty for abstract contracts and interfaces.
fn object(v: Option<&Value>) -> String {
    let s = v.and_then(Value::as_str).unwrap_or("");
    if s.is_empty() {
        String::new()
    } else if s.starts_with("0x") {
        s.to_string()
    } else {
        format!("0x{s}")
    }
}

/// Turn the compiler's standard-JSON output into contracts and diagnostics.
/// Errors in the sources are `evm.compilation_failed` with the compiler's messages.
pub fn read_output(info: CompilerInfo, output: &Value) -> ApiResult<Compilation> {
    let all: Vec<&Value> = output
        .get("errors")
        .and_then(Value::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let failed: Vec<Value> = all
        .iter()
        .filter(|e| matches!(e["severity"].as_str(), Some("error")))
        .map(|e| {
            let d = diagnostic(e);
            json!({ "code": d.code, "message": d.message, "location": d.location })
        })
        .collect();
    if !failed.is_empty() {
        let first = failed[0]["message"].as_str().unwrap_or("").to_string();
        return Err(ApiError::new(
            &errors::COMPILATION_FAILED,
            format!(
                "The compiler reported {} error(s). First: {}",
                failed.len(),
                first.lines().next().unwrap_or("")
            ),
        )
        .with("errors", Value::Array(failed)));
    }
    let diagnostics = all.iter().map(|e| diagnostic(e)).collect();
    let mut contracts = Vec::new();
    if let Some(Value::Object(files)) = output.get("contracts") {
        for (source, named) in files {
            let Some(named) = named.as_object() else {
                continue;
            };
            for (name, c) in named {
                let evm = c.get("evm").unwrap_or(&Value::Null);
                let deployed = object(evm.pointer("/deployedBytecode/object"));
                let creation = object(evm.pointer("/bytecode/object"));
                if creation.is_empty() && deployed.is_empty() {
                    continue; // interface or abstract contract
                }
                let trailer = util::hex_bytes("deployed_bytecode", &deployed)
                    .ok()
                    .and_then(|b| bytecode::trailer(&b))
                    .map(|t| t.fields);
                let ids = evm.pointer("/methodIdentifiers").and_then(Value::as_object);
                contracts.push(Compiled {
                    source: source.clone(),
                    name: name.clone(),
                    abi: c.get("abi").cloned().unwrap_or_else(|| json!([])),
                    bytecode: creation,
                    deployed_bytecode: deployed,
                    method_identifiers: ids
                        .map(|m| {
                            m.iter()
                                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                                .collect()
                        })
                        .unwrap_or_default(),
                    storage_layout: c.get("storageLayout").cloned(),
                    immutable_references: ranges(
                        evm.pointer("/deployedBytecode/immutableReferences"),
                    ),
                    link_references: link_ranges(evm.pointer("/deployedBytecode/linkReferences")),
                    metadata: trailer,
                });
            }
        }
    }
    Ok(Compilation {
        compiler: info,
        contracts,
        diagnostics,
    })
}

/// Run the job in the toolchain container and read the answer.
pub async fn compile(ctx: &Ctx, job: &Job) -> ApiResult<Compilation> {
    job.check()?;
    let request = json!({
        "language": job.language.as_str(),
        "version": job.compiler_version,
        "standard_json": job.standard_json(),
    });
    let answer = ctx.tool(TOOL, request).await?;
    match answer["status"].as_str() {
        Some("ok") => {
            let info = CompilerInfo {
                language: job.language.as_str().to_string(),
                version: job.compiler_version.clone(),
                long_version: answer["long_version"].as_str().unwrap_or("").to_string(),
            };
            read_output(info, &answer["output"])
        }
        Some("timeout") => Err(ApiError::of(&errors::COMPILE_TIMEOUT)),
        Some("too_large") => Err(ApiError::of(&errors::COMPILE_OUTPUT_TOO_LARGE)),
        Some("busy") => Err(ApiError::upstream("the compiler pool is busy")),
        Some("unknown_compiler") => Err(ApiError::internal(
            "the image does not have a compiler the core lists",
        )),
        Some(other) => Err(ApiError::internal(format!(
            "toolchain answered {other}: {}",
            answer["message"].as_str().unwrap_or("")
        ))),
        None => Err(ApiError::internal(
            "toolchain sent an answer without a status",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job() -> Job {
        Job {
            language: Language::Solidity,
            compiler_version: "0.8.28".into(),
            sources: BTreeMap::from([("A.sol".into(), "contract A {}".into())]),
            settings: Settings::default(),
        }
    }

    #[test]
    fn supported_versions_come_from_the_manifest() {
        let s = supported(Language::Solidity);
        assert!(s.contains(&"0.8.28".to_string()) && s.contains(&"0.5.17".to_string()));
        assert_eq!(supported(Language::Vyper), vec!["0.4.3", "0.3.10"]);
    }

    #[test]
    fn check_rejects_what_the_container_would_not_compile() {
        assert!(job().check().is_ok());
        let mut j = job();
        j.compiler_version = "0.8.99".into();
        assert_eq!(j.check().unwrap_err().code(), "evm.unsupported_compiler");
        let mut j = job();
        j.sources.insert("../etc/passwd".into(), "x".into());
        assert_eq!(j.check().unwrap_err().code(), "invalid_input");
        let mut j = job();
        j.sources.clear();
        assert!(j.check().is_err());
        let mut j = job();
        j.language = Language::Vyper;
        j.compiler_version = "0.4.3".into();
        j.settings.via_ir = Some(true);
        assert!(j.check().is_err());
        let mut j = job();
        j.settings.metadata_hash = Some("sha".into());
        assert!(j.check().is_err());
    }

    #[test]
    fn standard_json_has_a_fixed_output_selection() {
        let mut j = job();
        j.settings.optimizer = Some(Optimizer {
            enabled: true,
            runs: Some(1000),
        });
        j.settings.metadata_hash = Some("none".into());
        let v = j.standard_json();
        assert_eq!(
            v["settings"]["optimizer"],
            json!({ "enabled": true, "runs": 1000 })
        );
        assert_eq!(v["settings"]["metadata"]["bytecodeHash"], "none");
        assert_eq!(v["sources"]["A.sol"]["content"], "contract A {}");
        assert!(
            v["settings"]["outputSelection"]["*"]["*"]
                .as_array()
                .unwrap()
                .len()
                >= 8
        );
    }

    #[test]
    fn source_errors_become_one_error_with_the_messages() {
        let out = json!({ "errors": [
            { "severity": "warning", "message": "unused", "errorCode": "2072" },
            { "severity": "error", "errorCode": "7576", "formattedMessage": "DeclarationError: Undeclared identifier.\n --> A.sol:1:1",
              "sourceLocation": { "file": "A.sol", "start": 4, "end": 9 } } ] });
        let info = CompilerInfo {
            language: "solidity".into(),
            version: "0.8.28".into(),
            long_version: "0.8.28+commit.7893614a".into(),
        };
        let e = read_output(info, &out).unwrap_err();
        assert_eq!(e.code(), "evm.compilation_failed");
        assert_eq!(e.extra["errors"][0]["location"], "A.sol:4-9");
    }

    #[test]
    fn interfaces_are_skipped_and_references_are_read() {
        let out = json!({ "contracts": { "A.sol": {
            "I": { "abi": [], "evm": { "bytecode": { "object": "" }, "deployedBytecode": { "object": "" } } },
            "C": { "abi": [], "evm": {
                "bytecode": { "object": "6080" },
                "deployedBytecode": { "object": "6000", "immutableReferences": { "7": [ { "start": 1, "length": 32 } ] },
                    "linkReferences": { "L.sol": { "L": [ { "start": 4, "length": 20 } ] } } },
                "methodIdentifiers": { "f()": "26121ff0" } } } } } });
        let info = CompilerInfo {
            language: "solidity".into(),
            version: "0.8.28".into(),
            long_version: String::new(),
        };
        let c = read_output(info, &out).unwrap();
        assert_eq!(c.contracts.len(), 1);
        let c = &c.contracts[0];
        assert_eq!(c.deployed_bytecode, "0x6000");
        assert_eq!(
            c.immutable_references["7"],
            vec![Range {
                start: 1,
                length: 32
            }]
        );
        assert_eq!(
            c.link_references["L.sol:L"],
            vec![Range {
                start: 4,
                length: 20
            }]
        );
        assert_eq!(c.method_identifiers["f()"], "26121ff0");
    }
}
