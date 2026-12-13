//! `evm.proof.verify`: check Merkle-Patricia proofs. `account` and `storage`
//! proofs are the ones `eth_getProof` returns; `trie` checks any key in any
//! Ethereum trie (transactions, receipts, a custom trie). The root is given, or
//! read from a node as the state root of a block.
//!
//! Zero-knowledge proofs are not verified: no verifier small and safe enough
//! to run in a Worker is part of this API, and an answer that cannot be
//! trusted is worse than none.

use crate::mpt::{self, Lookup};
use crate::{errors, node, util};
use alloy_primitives::{B256, U256, keccak256};
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::{Api, Ctx};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Proof types this API verifies.
pub const SUPPORTED: [&str; 3] = ["account", "storage", "trie"];

const MAX_NODES: usize = 64;
const MAX_NODE_BYTES: usize = 65_536;
const MAX_STORAGE_PROOFS: usize = 128;

/// The account fields you expect the proof to show. Every field is optional.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExpectedAccount {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    /// Wei.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<String>,
    /// Root of the account's storage trie, 32 bytes hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_hash: Option<String>,
    /// Keccak-256 of the account's code, 32 bytes hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_hash: Option<String>,
}

/// One entry of `storageProof` in an `eth_getProof` answer.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StorageProof {
    /// The storage slot: hex or decimal, as eth_getProof returns it.
    pub key: String,
    /// The value you expect in the slot (hex or decimal). Without it the proof only has to be valid, and the value it shows is reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Trie nodes from the storage root down, 0x hex each.
    pub proof: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProofInput {
    /// `account` (an account proof, plus optional storage proofs against its storage root), `storage` (storage proofs against `root`) or `trie` (one key of any trie). Anything else, such as `zk`, is refused.
    pub proof_type: String,
    /// The trie root, 32 bytes hex: the state root for `account`, the storage root for `storage`, the trie's root for `trie`. For `account` it may be left out when `network` and `block` are sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// `account` without `root`: the network whose node tells the state root, for example `evm:1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    /// `account` without `root`: a block number (decimal or 0x hex) or `latest`, `safe`, `finalized`. The root is only as trustworthy as the node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<String>,
    /// `account`: the address the proof is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// `account`: `accountProof` from eth_getProof.
    #[serde(default)]
    pub account_proof: Vec<String>,
    /// `account`: the account fields you expect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<ExpectedAccount>,
    /// `account` and `storage`: `storageProof` from eth_getProof.
    #[serde(default)]
    pub storage_proofs: Vec<StorageProof>,
    /// `trie`: the key, 0x hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// `trie`: hash the key with keccak-256 before the lookup, as the state and storage tries do.
    #[serde(default)]
    pub hash_key: bool,
    /// `trie`: the value you expect at the key, 0x hex (as stored in the leaf).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// `trie`: expect the key to be provably absent.
    #[serde(default)]
    pub expect_absent: bool,
    /// `trie`: the proof nodes, 0x hex each.
    #[serde(default)]
    pub proof: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AccountResult {
    /// False when the proof shows the account is not in the state trie. It then reads as an empty account.
    pub exists: bool,
    pub nonce: String,
    pub balance: String,
    pub storage_hash: String,
    pub code_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StorageResult {
    pub key: String,
    /// The value the proof shows, 32 bytes hex. Zero when the slot is empty.
    pub value: String,
    /// False when the slot is provably empty.
    pub exists: bool,
    /// The proof holds and matches the expected value, if one was sent.
    pub valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TrieResult {
    /// Whether the key holds a value.
    pub found: bool,
    /// The leaf value, 0x hex, when found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProofOutput {
    pub proof_type: String,
    /// Every check passed: the proofs hold against the root and match what you expected.
    pub valid: bool,
    /// The root the proofs were checked against.
    pub root: String,
    /// `input`, or `node` when it was read as the state root of `block`.
    pub root_source: String,
    /// The block number the node reported, when the root came from a node.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<AccountResult>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub storage: Vec<StorageResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trie: Option<TrieResult>,
    /// Why `valid` is false, when it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The proof types this API verifies. Zero-knowledge proofs are not among them.
    pub supported_proof_types: Vec<String>,
    pub summary: String,
}

fn nodes(field: &str, list: &[String]) -> ApiResult<Vec<Vec<u8>>> {
    if list.len() > MAX_NODES {
        return Err(ApiError::invalid(
            field,
            format!("At most {MAX_NODES} proof nodes."),
        ));
    }
    list.iter()
        .enumerate()
        .map(|(i, h)| {
            let f = format!("{field}[{i}]");
            if h.len() > MAX_NODE_BYTES * 2 + 2 {
                return Err(ApiError::invalid(&f, "Proof node is too large."));
            }
            util::hex_bytes(&f, h)
        })
        .collect()
}

fn opt_u256(field: &str, v: &Option<String>) -> ApiResult<Option<U256>> {
    v.as_deref().map(|s| util::u256(field, s)).transpose()
}

fn opt_hash(field: &str, v: &Option<String>) -> ApiResult<Option<B256>> {
    v.as_deref().map(|s| util::b256(field, s)).transpose()
}

fn slot_bytes(field: &str, s: &str) -> ApiResult<[u8; 32]> {
    Ok(util::u256(field, s)?.to_be_bytes())
}

fn h(b: &B256) -> String {
    util::hex0x(b.as_slice())
}

fn word_hex(v: U256) -> String {
    util::hex0x(&v.to_be_bytes::<32>())
}

fn supported() -> Vec<String> {
    SUPPORTED.iter().map(|s| (*s).to_string()).collect()
}

/// Read the state root of `block` from a node.
async fn node_state_root(
    ctx: &Ctx,
    network: &str,
    block: &str,
) -> ApiResult<(B256, Option<String>)> {
    node::check_network("network", network)?;
    let tag = match block {
        "latest" | "safe" | "finalized" => block.to_string(),
        n => node::qty_hex(util::u256("block", n)?),
    };
    let v = ctx
        .rpc(network, "eth_getBlockByNumber", json!([tag, false]))
        .await?;
    let root = v
        .get("stateRoot")
        .and_then(Value::as_str)
        .and_then(|s| util::b256("stateRoot", s).ok())
        .ok_or_else(|| {
            ApiError::new(
                &errors::BAD_NODE_RESPONSE,
                "eth_getBlockByNumber: the block has no state root (is it a known block?)",
            )
        })?;
    let number = v
        .get("number")
        .and_then(|n| node::quantity("eth_getBlockByNumber", n).ok())
        .map(node::dec);
    Ok((root, number))
}

/// Verify storage proofs against `storage_root`.
fn check_storage(storage_root: B256, proofs: &[StorageProof]) -> ApiResult<Vec<StorageResult>> {
    let mut out = Vec::new();
    for (i, sp) in proofs.iter().enumerate() {
        let slot = slot_bytes(&format!("storage_proofs[{i}].key"), &sp.key)?;
        let want = opt_u256(&format!("storage_proofs[{i}].value"), &sp.value)?;
        let proof = nodes(&format!("storage_proofs[{i}].proof"), &sp.proof)?;
        let key_hex = util::hex0x(&slot);
        let shown = match mpt::lookup(storage_root, keccak256(slot).as_slice(), &proof) {
            Ok(Lookup::Absent) => Ok((U256::ZERO, false)),
            Ok(Lookup::Found(v)) => mpt::decode_storage_value(&v).map(|n| (n, true)),
            Err(e) => Err(e),
        };
        out.push(match shown {
            Ok((value, exists)) => {
                let mismatch = want.is_some_and(|w| w != value);
                StorageResult {
                    key: key_hex,
                    value: word_hex(value),
                    exists,
                    valid: !mismatch,
                    reason: mismatch.then(|| "The proof shows a different value.".to_string()),
                }
            }
            Err(e) => StorageResult {
                key: key_hex,
                value: word_hex(U256::ZERO),
                exists: false,
                valid: false,
                reason: Some(e),
            },
        });
    }
    Ok(out)
}

fn empty_account() -> mpt::AccountLeaf {
    mpt::AccountLeaf {
        nonce: 0,
        balance: U256::ZERO,
        storage_root: mpt::EMPTY_ROOT,
        code_hash: keccak256([]),
    }
}

fn account_mismatch(want: &ExpectedAccount, got: &mpt::AccountLeaf) -> ApiResult<Option<String>> {
    if let Some(n) = opt_u256("account.nonce", &want.nonce)?
        && n != U256::from(got.nonce)
    {
        return Ok(Some("The proof shows a different nonce.".into()));
    }
    if let Some(b) = opt_u256("account.balance", &want.balance)?
        && b != got.balance
    {
        return Ok(Some("The proof shows a different balance.".into()));
    }
    if let Some(s) = opt_hash("account.storage_hash", &want.storage_hash)?
        && s != got.storage_root
    {
        return Ok(Some("The proof shows a different storage hash.".into()));
    }
    if let Some(c) = opt_hash("account.code_hash", &want.code_hash)?
        && c != got.code_hash
    {
        return Ok(Some("The proof shows a different code hash.".into()));
    }
    Ok(None)
}

async fn account(input: &ProofInput, ctx: &Ctx) -> ApiResult<ProofOutput> {
    let addr_text = input
        .address
        .as_deref()
        .ok_or_else(|| ApiError::invalid("address", "`account` proofs need `address`."))?;
    let addr = util::address("address", addr_text)?;
    let (root, source, number) = match input.root.as_deref() {
        Some(r) => (util::b256("root", r)?, "input", None),
        None => {
            let (Some(net), Some(block)) = (input.network.as_deref(), input.block.as_deref())
            else {
                return Err(ApiError::invalid(
                    "root",
                    "Send `root`, or `network` and `block` to read the state root from a node.",
                ));
            };
            let (r, n) = node_state_root(ctx, net, block).await?;
            (r, "node", n)
        }
    };
    let proof = nodes("account_proof", &input.account_proof)?;
    let expected = input.account.clone().unwrap_or_default();
    let mut out = ProofOutput {
        proof_type: "account".into(),
        valid: false,
        root: h(&root),
        root_source: source.into(),
        block_number: number,
        account: None,
        storage: Vec::new(),
        trie: None,
        reason: None,
        supported_proof_types: supported(),
        summary: String::new(),
    };
    let leaf = match mpt::lookup(root, keccak256(addr).as_slice(), &proof) {
        Ok(Lookup::Absent) => Ok((empty_account(), false)),
        Ok(Lookup::Found(v)) => mpt::decode_account(&v).map(|a| (a, true)),
        Err(e) => Err(e),
    };
    let (acct, exists) = match leaf {
        Ok(x) => x,
        Err(e) => {
            out.summary = format!("The account proof is not valid: {e}.");
            out.reason = Some(e);
            return Ok(out);
        }
    };
    out.account = Some(AccountResult {
        exists,
        nonce: acct.nonce.to_string(),
        balance: node::dec(acct.balance),
        storage_hash: h(&acct.storage_root),
        code_hash: h(&acct.code_hash),
    });
    out.reason = account_mismatch(&expected, &acct)?;
    out.storage = check_storage(acct.storage_root, &input.storage_proofs)?;
    let storage_ok = out.storage.iter().all(|s| s.valid);
    out.valid = out.reason.is_none() && storage_ok;
    if out.reason.is_none() && !storage_ok {
        out.reason = Some("A storage proof is not valid or shows another value.".into());
    }
    out.summary = if out.valid {
        format!(
            "The proof holds: {} is {} at state root {}.",
            crate::abi::checksum(&addr),
            if exists {
                "in the state trie"
            } else {
                "provably not in the state trie"
            },
            out.root
        )
    } else {
        format!(
            "The proof does not hold: {}",
            out.reason.as_deref().unwrap_or("check failed.")
        )
    };
    Ok(out)
}

fn storage(input: &ProofInput) -> ApiResult<ProofOutput> {
    let root_text = input.root.as_deref().ok_or_else(|| {
        ApiError::invalid("root", "`storage` proofs need the storage root in `root`.")
    })?;
    let root = util::b256("root", root_text)?;
    if input.storage_proofs.is_empty() {
        return Err(ApiError::invalid(
            "storage_proofs",
            "Send at least one storage proof.",
        ));
    }
    let results = check_storage(root, &input.storage_proofs)?;
    let valid = results.iter().all(|s| s.valid);
    Ok(ProofOutput {
        proof_type: "storage".into(),
        valid,
        root: h(&root),
        root_source: "input".into(),
        block_number: None,
        account: None,
        reason: (!valid)
            .then(|| "A storage proof is not valid or shows another value.".to_string()),
        summary: if valid {
            format!(
                "All {} storage proofs hold against {}.",
                results.len(),
                h(&root)
            )
        } else {
            "A storage proof does not hold.".into()
        },
        storage: results,
        trie: None,
        supported_proof_types: supported(),
    })
}

fn trie(input: &ProofInput) -> ApiResult<ProofOutput> {
    let root_text = input
        .root
        .as_deref()
        .ok_or_else(|| ApiError::invalid("root", "`trie` proofs need `root`."))?;
    let root = util::b256("root", root_text)?;
    let key_text = input
        .key
        .as_deref()
        .ok_or_else(|| ApiError::invalid("key", "`trie` proofs need `key`."))?;
    let raw_key = util::hex_bytes("key", key_text)?;
    if raw_key.len() > 1024 {
        return Err(ApiError::invalid("key", "At most 1,024 bytes."));
    }
    let key = if input.hash_key {
        keccak256(&raw_key).to_vec()
    } else {
        raw_key
    };
    let want = input
        .value
        .as_deref()
        .map(|v| util::hex_bytes("value", v))
        .transpose()?;
    if want.is_some() && input.expect_absent {
        return Err(ApiError::invalid(
            "expect_absent",
            "Send `value` or `expect_absent`, not both.",
        ));
    }
    let proof = nodes("proof", &input.proof)?;
    let mut out = ProofOutput {
        proof_type: "trie".into(),
        valid: false,
        root: h(&root),
        root_source: "input".into(),
        block_number: None,
        account: None,
        storage: Vec::new(),
        trie: None,
        reason: None,
        supported_proof_types: supported(),
        summary: String::new(),
    };
    match mpt::lookup(root, &key, &proof) {
        Err(e) => {
            out.summary = format!("The proof is not valid: {e}.");
            out.reason = Some(e);
        }
        Ok(found) => {
            let (is_found, value) = match &found {
                Lookup::Found(v) => (true, Some(util::hex0x(v))),
                Lookup::Absent => (false, None),
            };
            out.trie = Some(TrieResult {
                found: is_found,
                value,
            });
            let mismatch = match (&want, &found) {
                (Some(w), Lookup::Found(v)) if w != v => Some("The key holds a different value."),
                (Some(_), Lookup::Absent) => Some("The key is not in the trie."),
                (None, Lookup::Found(_)) if input.expect_absent => Some("The key is in the trie."),
                _ => None,
            };
            out.valid = mismatch.is_none();
            out.reason = mismatch.map(str::to_string);
            out.summary = match mismatch {
                None if is_found => {
                    format!("The proof holds: the key has a value under {}.", out.root)
                }
                None => format!(
                    "The proof holds: the key is not in the trie under {}.",
                    out.root
                ),
                Some(m) => {
                    format!("The proof is valid, but it does not match what you expected: {m}")
                }
            };
        }
    }
    Ok(out)
}

pub async fn verify(input: ProofInput, ctx: Ctx) -> ApiResult<ProofOutput> {
    if input.storage_proofs.len() > MAX_STORAGE_PROOFS {
        return Err(ApiError::invalid(
            "storage_proofs",
            format!("At most {MAX_STORAGE_PROOFS} storage proofs."),
        ));
    }
    match input.proof_type.as_str() {
        "account" => account(&input, &ctx).await,
        "storage" => storage(&input),
        "trie" => trie(&input),
        other => Err(ApiError::new(
            &errors::UNSUPPORTED_PROOF_TYPE,
            format!("Proof type `{other}` is not supported. Supported: account, storage, trie."),
        )
        .with_field("proof_type")),
    }
}

/// `evm.proof.verify` 1.0.0.
pub fn verify_v1() -> Api {
    Api::builder::<ProofInput, ProofOutput>("evm.proof.verify", "1.0.0")
        .summary("Verify a Merkle-Patricia proof")
        .description("Verifies `eth_getProof` account and storage proofs, or any key of any Ethereum trie, against a root you give or the state root of a block read from a node. Reports the proven nonce, balance, storage hash, code hash and slot values, and whether they match what you expected. Inclusion and exclusion proofs are both checked. Supported proof types: account, storage, trie. Zero-knowledge proofs are not verified.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_NUMBER,
            &errors::UNSUPPORTED_PROOF_TYPE,
            &errors::BAD_NODE_RESPONSE,
            &errors::FORBIDDEN_SECRET,
        ])
        .vectors(include_str!("../../vectors/evm.proof.verify.v1.json"))
        .handler_async(verify)
}
