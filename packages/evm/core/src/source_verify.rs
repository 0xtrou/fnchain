//! `evm.source.verify`: compile the given sources and compare the runtime
//! bytecode with the code on chain, or with bytecode you send.
//!
//! Match types, from strongest to weakest:
//! - `exact`: the runtime code is identical, including the metadata trailer
//!   (compiler version, metadata hash). The sources are the ones that were built.
//! - `metadata_differs`: identical except for the CBOR metadata trailer. The code
//!   behaves the same; the sources differ in something that does not reach the
//!   bytecode (comments, whitespace, file paths, names of unused items).
//! - `none`: the code differs. `first_difference` is the offset of the first byte.
//!
//! Immutable variables and library addresses are filled in by the deployer, so
//! the bytes at their positions are read from the chain, copied into the compiled
//! code and returned in `immutables` and `libraries`. Only runtime code is
//! compared: constructor arguments are not part of it.

use crate::toolchain::{self, Compiled, CompilerInfo, Job, Language, Range, Settings};
use crate::{abi, bytecode, errors, util};
use alloy_primitives::keccak256;
use fnchain_shared_core::{ApiError, ApiResult, networks};
use fnchain_shared_engine::{Api, Ctx};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyInput {
    #[serde(default)]
    pub language: Language,
    /// Exact compiler version, for example `0.8.28`.
    pub compiler_version: String,
    /// File path to file content, exactly as compiled.
    pub sources: BTreeMap<String, String>,
    /// The settings the contract was compiled with: optimizer, EVM version, metadata hash and so on.
    #[serde(default)]
    pub settings: Settings,
    /// Contract to verify: `Name`, or `path/File.sol:Name` if two files declare the same name.
    pub contract: String,
    /// Network of the deployed contract, for example `evm:1`. Needed with `address`.
    #[serde(default)]
    pub network: Option<String>,
    /// Deployed contract. The runtime code is read with eth_getCode.
    #[serde(default)]
    pub address: Option<String>,
    /// Runtime bytecode to compare with, as 0x hex. Use instead of `network` and `address`.
    #[serde(default)]
    pub bytecode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContractRef {
    pub source: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct VerifyOutput {
    /// True for `exact` and `metadata_differs`.
    pub verified: bool,
    /// `exact`, `metadata_differs` or `none`.
    pub match_type: String,
    pub contract: ContractRef,
    pub compiler: CompilerInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    /// Checksummed address, when one was sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Size of the compiled runtime code in bytes.
    pub compiled_size: usize,
    /// Size of the code that was compared with, in bytes.
    pub onchain_size: usize,
    /// keccak256 of the code that was compared with.
    pub onchain_code_hash: String,
    /// Immutable variable id to the value found in the deployed code.
    pub immutables: BTreeMap<String, String>,
    /// Library `path:Name` to the address found in the deployed code.
    pub libraries: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compiled_metadata: Option<Map<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub onchain_metadata: Option<Map<String, Value>>,
    /// Offset of the first differing byte when `match_type` is `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_difference: Option<usize>,
    pub summary: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Match {
    Exact,
    MetadataDiffers,
    None,
}

#[derive(Debug)]
pub struct Comparison {
    pub kind: Match,
    pub immutables: BTreeMap<String, String>,
    pub libraries: BTreeMap<String, String>,
    pub first_difference: Option<usize>,
}

/// Copy the bytes at `ranges` from the chain code into `compiled`; false if a range is outside either.
fn fill(
    compiled: &mut [u8],
    onchain: &[u8],
    ranges: &BTreeMap<String, Vec<Range>>,
    values: &mut BTreeMap<String, String>,
    tail: usize,
) -> bool {
    for (id, rs) in ranges {
        for r in rs {
            let end = r.start + r.length;
            if end > compiled.len() || end > onchain.len() {
                return false;
            }
            compiled[r.start..end].copy_from_slice(&onchain[r.start..end]);
            // A library address is the last 20 bytes of its 32-byte slot in some builds.
            let take = tail.min(r.length);
            values
                .entry(id.clone())
                .or_insert_with(|| util::hex0x(&onchain[end - take..end]));
        }
    }
    true
}

/// Compare compiled runtime code with the code on chain.
pub fn compare(
    compiled: &[u8],
    onchain: &[u8],
    immutable_refs: &BTreeMap<String, Vec<Range>>,
    link_refs: &BTreeMap<String, Vec<Range>>,
) -> Comparison {
    let mut c = compiled.to_vec();
    let mut immutables = BTreeMap::new();
    let mut libraries = BTreeMap::new();
    let in_range = fill(&mut c, onchain, immutable_refs, &mut immutables, 32)
        && fill(&mut c, onchain, link_refs, &mut libraries, 20);
    let done = |kind, first_difference| Comparison {
        kind,
        immutables: immutables.clone(),
        libraries: libraries.clone(),
        first_difference,
    };
    if in_range && c == onchain {
        return done(Match::Exact, None);
    }
    // The metadata trailer is the last bytes; compare everything before it.
    let body = |code: &[u8]| bytecode::trailer(code).map_or(code.len(), |t| t.start);
    let (bc, bo) = (body(&c), body(onchain));
    if in_range && bc == bo && c[..bc] == onchain[..bo] && bc < c.len() && bo < onchain.len() {
        return done(Match::MetadataDiffers, None);
    }
    let first = c
        .iter()
        .zip(onchain)
        .position(|(a, b)| a != b)
        .unwrap_or(c.len().min(onchain.len()));
    done(Match::None, Some(first))
}

fn pick<'a>(all: &'a [Compiled], want: &str) -> ApiResult<&'a Compiled> {
    let (path, name) = match want.rsplit_once(':') {
        Some((p, n)) => (Some(p), n),
        None => (None, want),
    };
    let hits: Vec<&Compiled> = all
        .iter()
        .filter(|c| c.name == name && path.is_none_or(|p| c.source == p))
        .collect();
    match hits.as_slice() {
        [one] => Ok(one),
        other => {
            let available: Vec<String> = all
                .iter()
                .map(|c| format!("{}:{}", c.source, c.name))
                .collect();
            let why = if other.is_empty() {
                format!("`{want}` is not a contract with bytecode in the sources.")
            } else {
                format!("`{want}` matches several contracts; send `path:Name`.")
            };
            Err(ApiError::new(&errors::CONTRACT_NOT_FOUND, why)
                .with_field("contract")
                .with("available", json!(available)))
        }
    }
}

async fn chain_code(ctx: &Ctx, input: &VerifyInput) -> ApiResult<(Vec<u8>, Option<String>)> {
    if let Some(code) = &input.bytecode {
        if input.address.is_some() || input.network.is_some() {
            return Err(ApiError::invalid(
                "bytecode",
                "Send `bytecode`, or `network` with `address`, not both.",
            ));
        }
        return Ok((util::hex_bytes("bytecode", code)?, None));
    }
    let (Some(network), Some(address)) = (&input.network, &input.address) else {
        return Err(ApiError::invalid(
            "address",
            "Send `network` with `address`, or send `bytecode`.",
        ));
    };
    if !networks::is_allowed(network) {
        return Err(ApiError::invalid(
            "network",
            "Unsupported network. Send one of the supported networks, for example `evm:1`.",
        ));
    }
    let a = util::address("address", address)?;
    let checksummed = abi::checksum(&a);
    let got = ctx
        .rpc(network, "eth_getCode", json!([checksummed, "latest"]))
        .await?;
    let hex = got
        .as_str()
        .ok_or_else(|| ApiError::upstream("node returned a non-string code"))?;
    let code = util::hex_bytes("code", hex)
        .map_err(|_| ApiError::upstream("node returned invalid hex for the code"))?;
    if code.is_empty() {
        return Err(ApiError::of(&errors::NO_CODE_AT_ADDRESS).with_field("address"));
    }
    Ok((code, Some(checksummed)))
}

pub async fn verify(input: VerifyInput, ctx: Ctx) -> ApiResult<VerifyOutput> {
    let job = Job {
        language: input.language,
        compiler_version: input.compiler_version.clone(),
        sources: input.sources.clone(),
        settings: input.settings.clone(),
    };
    job.check()?;
    let (onchain, address) = chain_code(&ctx, &input).await?;
    let done = toolchain::compile(&ctx, &job).await?;
    let contract = pick(&done.contracts, &input.contract)?;
    let runtime = util::hex_bytes("deployed_bytecode", &contract.deployed_bytecode)?;
    let cmp = compare(
        &runtime,
        &onchain,
        &contract.immutable_references,
        &contract.link_references,
    );
    let (match_type, verified, summary) = match cmp.kind {
        Match::Exact => (
            "exact",
            true,
            format!(
                "{} matches: the runtime code is identical, metadata included.",
                contract.name
            ),
        ),
        Match::MetadataDiffers => (
            "metadata_differs",
            true,
            format!(
                "{} matches except for the metadata trailer: the code is the same, the sources differ in comments, paths or other items that do not reach the bytecode.",
                contract.name
            ),
        ),
        Match::None => (
            "none",
            false,
            format!(
                "{} does not match: the first differing byte is at offset {}.",
                contract.name,
                cmp.first_difference.unwrap_or(0)
            ),
        ),
    };
    Ok(VerifyOutput {
        verified,
        match_type: match_type.into(),
        contract: ContractRef {
            source: contract.source.clone(),
            name: contract.name.clone(),
        },
        compiler: done.compiler.clone(),
        network: input.network.filter(|_| address.is_some()),
        address,
        compiled_size: runtime.len(),
        onchain_size: onchain.len(),
        onchain_code_hash: util::hex0x(keccak256(&onchain).as_slice()),
        immutables: cmp.immutables,
        libraries: cmp.libraries,
        compiled_metadata: bytecode::trailer(&runtime).map(|t| t.fields),
        onchain_metadata: bytecode::trailer(&onchain).map(|t| t.fields),
        first_difference: cmp.first_difference,
        summary,
    })
}

/// `evm.source.verify` 1.0.0.
pub fn verify_v1() -> Api {
    Api::builder::<VerifyInput, VerifyOutput>("evm.source.verify", "1.0.0")
        .summary("Verify source code against deployed bytecode")
        .description("Compiles the sources with the given compiler version and settings in the toolchain container, reads the runtime code from the node (eth_getCode through the `RPC_<NETWORK>` secret) or takes `bytecode`, and compares them. Returns `exact` when identical, `metadata_differs` when only the CBOR metadata trailer differs, and `none` with the first differing offset otherwise. Immutable variables and library addresses are read from the deployed code and returned. Only runtime code is compared; constructor arguments are not part of it. The compiler versions are those of `evm.source.compile`.")
        .errors(&[
            &errors::UNSUPPORTED_COMPILER,
            &errors::COMPILATION_FAILED,
            &errors::COMPILE_TIMEOUT,
            &errors::COMPILE_OUTPUT_TOO_LARGE,
            &errors::CONTRACT_NOT_FOUND,
            &errors::NO_CODE_AT_ADDRESS,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_HEX,
            &errors::FORBIDDEN_SECRET,
        ])
        .vectors(include_str!("../../vectors/evm.source.verify.v1.json"))
        .handler_async(verify)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(items: &[(&str, usize, usize)]) -> BTreeMap<String, Vec<Range>> {
        let mut m: BTreeMap<String, Vec<Range>> = BTreeMap::new();
        for (id, start, length) in items {
            m.entry((*id).into()).or_default().push(Range {
                start: *start,
                length: *length,
            });
        }
        m
    }

    /// code, then a trailer `a1 64 "solc" 43 00 08 1c` plus its length.
    fn with_trailer(body: &[u8], solc: [u8; 3]) -> Vec<u8> {
        let mut c = body.to_vec();
        let mut cbor = vec![0xa1, 0x64];
        cbor.extend_from_slice(b"solc");
        cbor.extend_from_slice(&[0x43, solc[0], solc[1], solc[2]]);
        c.extend_from_slice(&cbor);
        c.extend_from_slice(&(cbor.len() as u16).to_be_bytes());
        c
    }

    #[test]
    fn identical_code_is_exact() {
        let c = with_trailer(&[1, 2, 3, 4], [0, 8, 28]);
        let r = compare(&c, &c, &BTreeMap::new(), &BTreeMap::new());
        assert_eq!(r.kind, Match::Exact);
    }

    #[test]
    fn only_the_trailer_differing_is_metadata_differs() {
        let a = with_trailer(&[1, 2, 3, 4], [0, 8, 28]);
        let b = with_trailer(&[1, 2, 3, 4], [0, 8, 29]);
        assert_eq!(
            compare(&a, &b, &BTreeMap::new(), &BTreeMap::new()).kind,
            Match::MetadataDiffers
        );
    }

    #[test]
    fn a_changed_body_byte_is_none_with_its_offset() {
        let a = with_trailer(&[1, 2, 3, 4], [0, 8, 28]);
        let b = with_trailer(&[1, 2, 9, 4], [0, 8, 28]);
        let r = compare(&a, &b, &BTreeMap::new(), &BTreeMap::new());
        assert_eq!((r.kind, r.first_difference), (Match::None, Some(2)));
    }

    #[test]
    fn immutables_and_libraries_are_read_from_the_chain() {
        // 4 code bytes, a 32-byte immutable slot, a 20-byte library slot
        let mut compiled = vec![0xaa; 4];
        compiled.extend([0u8; 32]);
        compiled.extend([0u8; 20]);
        let mut chain = compiled.clone();
        chain[35] = 7; // immutable value 7 in the last byte of its slot
        chain[55] = 0x11; // library address ends in 11
        let r = compare(
            &compiled,
            &chain,
            &refs(&[("5", 4, 32)]),
            &refs(&[("L.sol:L", 36, 20)]),
        );
        assert_eq!(r.kind, Match::Exact);
        assert!(r.immutables["5"].ends_with("07"));
        assert!(r.libraries["L.sol:L"].ends_with("11"));
        assert_eq!(r.libraries["L.sol:L"].len(), 2 + 40);
    }

    #[test]
    fn a_reference_outside_the_code_cannot_match() {
        let c = vec![1, 2, 3];
        let r = compare(&c, &c, &refs(&[("1", 2, 32)]), &BTreeMap::new());
        assert_eq!(r.kind, Match::None);
    }

    #[test]
    fn pick_handles_names_paths_and_ambiguity() {
        let mk = |s: &str, n: &str| Compiled {
            source: s.into(),
            name: n.into(),
            abi: json!([]),
            bytecode: "0x00".into(),
            deployed_bytecode: "0x00".into(),
            method_identifiers: BTreeMap::new(),
            storage_layout: None,
            immutable_references: BTreeMap::new(),
            link_references: BTreeMap::new(),
            metadata: None,
        };
        let all = vec![mk("a.sol", "T"), mk("b.sol", "T"), mk("a.sol", "U")];
        assert_eq!(pick(&all, "U").unwrap().source, "a.sol");
        assert_eq!(pick(&all, "b.sol:T").unwrap().source, "b.sol");
        assert_eq!(
            pick(&all, "T").unwrap_err().code(),
            "evm.contract_not_found"
        );
        assert_eq!(
            pick(&all, "Nope").unwrap_err().code(),
            "evm.contract_not_found"
        );
    }
}
