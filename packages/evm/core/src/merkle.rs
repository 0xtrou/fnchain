//! `evm.merkle.distribution`: a Merkle airdrop tree and one proof per wallet,
//! compatible with OpenZeppelin's `StandardMerkleTree` for `["address", "uint256"]`
//! leaves and with `MerkleProof.verify` (sorted pairs).
//!
//! - leaf = `keccak256(keccak256(abi.encode(address, amount)))`;
//! - leaves are sorted ascending and laid out at the end of a `2n - 1` array
//!   (`tree[2n - 2 - i]` is the i-th smallest leaf), parents are
//!   `keccak256(min(a, b) ++ max(a, b))`, the root is `tree[0]`;
//! - the result file has one JSON line per input row, in input order.
//!
//! Rows come inline (`rows`) or from an upload (`upload_id`, a CSV of
//! `address,amount`). An upload is read twice, so only the tree is held in
//! memory (32 bytes per node), never the rows.

use crate::{errors, util};
use alloy_primitives::{Address, B256, U256, keccak256};
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::{Api, Chunks, Ctx, JobIo, JobPlan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::rc::Rc;

/// Most rows one job takes: the tree is `2n - 1` nodes of 32 bytes, next to the
/// sorted leaves while it is built, inside a Worker's 128 MB.
pub const MAX_ROWS: usize = 500_000;
/// Result lines are written to the file in pieces of about this size.
const FLUSH: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Recipient, 0x-prefixed 20-byte address.
    pub address: String,
    /// Amount in the token's smallest unit, as a decimal string.
    pub amount: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MerkleInput {
    /// The recipients, for small lists (the request body is limited to 1 MB). Send this or `upload_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Row>>,
    /// An upload made with `POST /v1/uploads`: a CSV with one `address,amount` per line and an optional header line. Up to 500,000 rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upload_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MerkleOutput {
    /// The Merkle root to put in the distributor contract.
    pub root: String,
    pub leaf_count: u64,
    /// Sum of all amounts, in the smallest unit.
    pub total_amount: String,
    /// How a leaf is built from a row.
    pub leaf_encoding: String,
    /// Result file: NDJSON, one line per row `{index, address, amount, leaf, proof}`, in input order.
    pub result_format: String,
    pub summary: String,
}

fn hash_pair(a: &B256, b: &B256) -> B256 {
    let mut buf = [0u8; 64];
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    buf[..32].copy_from_slice(lo.as_slice());
    buf[32..].copy_from_slice(hi.as_slice());
    keccak256(buf)
}

/// `keccak256(keccak256(abi.encode(address, uint256)))`.
pub fn leaf_hash(address: &Address, amount: &U256) -> B256 {
    let mut buf = [0u8; 64];
    buf[12..32].copy_from_slice(address.as_slice());
    buf[32..].copy_from_slice(&amount.to_be_bytes::<32>());
    keccak256(keccak256(buf))
}

/// The tree in the array layout of the module comment.
pub struct Tree {
    nodes: Vec<B256>,
    leaves: usize,
}

impl Tree {
    /// `leaves` need not be sorted.
    pub fn build(mut leaves: Vec<B256>) -> Tree {
        leaves.sort_unstable();
        let n = leaves.len();
        let mut nodes = vec![B256::ZERO; (2 * n).saturating_sub(1)];
        for (i, leaf) in leaves.iter().enumerate() {
            nodes[2 * n - 2 - i] = *leaf;
        }
        drop(leaves);
        for i in (0..n.saturating_sub(1)).rev() {
            nodes[i] = hash_pair(&nodes[2 * i + 1], &nodes[2 * i + 2]);
        }
        Tree { nodes, leaves: n }
    }

    pub fn root(&self) -> B256 {
        self.nodes.first().copied().unwrap_or(B256::ZERO)
    }

    /// Proof for a leaf, or `None` when it is not in the tree.
    pub fn proof(&self, leaf: &B256) -> Option<Vec<B256>> {
        let n = self.leaves;
        // The leaves are stored in descending order.
        let at = self.nodes[n - 1..].binary_search_by(|p| leaf.cmp(p)).ok()?;
        let mut i = n - 1 + at;
        let mut out = Vec::new();
        while i > 0 {
            let sibling = if i % 2 == 1 { i + 1 } else { i - 1 };
            out.push(self.nodes[sibling]);
            i = (i - 1) / 2;
        }
        Some(out)
    }
}

/// Fold a proof into a root, the way `MerkleProof.verify` does.
pub fn root_from_proof(leaf: B256, proof: &[B256]) -> B256 {
    proof.iter().fold(leaf, |acc, p| hash_pair(&acc, p))
}

fn parse_row(field: &str, address: &str, amount: &str) -> ApiResult<(Address, U256)> {
    let a = util::address(field, address)?;
    let v = util::u256(field, amount)?;
    Ok((a, v))
}

fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn validate(i: &MerkleInput) -> ApiResult<JobPlan> {
    match (&i.rows, &i.upload_id) {
        (Some(_), Some(_)) | (None, None) => Err(ApiError::invalid(
            "rows",
            "Send either `rows` or `upload_id`.",
        )),
        (Some(rows), None) => {
            if rows.is_empty() {
                return Err(
                    ApiError::new(&errors::EMPTY_INPUT, "`rows` is empty.").with_field("rows")
                );
            }
            if rows.len() > MAX_ROWS {
                return Err(ApiError::new(
                    &errors::TOO_MANY_ROWS,
                    format!("A job takes at most {MAX_ROWS} rows."),
                )
                .with_field("rows"));
            }
            // Inline rows are checked whole at submit, so a mistake costs nothing and waits for nothing.
            let mut seen = std::collections::BTreeSet::new();
            for (n, r) in rows.iter().enumerate() {
                let (a, _) = parse_row(&format!("rows[{n}]"), &r.address, &r.amount)?;
                if !seen.insert(a) {
                    return Err(ApiError::new(
                        &errors::DUPLICATE_RECIPIENT,
                        format!("{} appears more than once.", a.to_checksum(None)),
                    )
                    .with_field(format!("rows[{n}]")));
                }
            }
            Ok(JobPlan {
                units: rows.len() as i64,
                uploads: Vec::new(),
            })
        }
        (None, Some(id)) => {
            if !id_ok(id) {
                return Err(ApiError::invalid("upload_id", "Not a valid upload id."));
            }
            Ok(JobPlan {
                units: 0,
                uploads: vec![id.clone()],
            })
        }
    }
}

type Parsed = (usize, Address, U256);

/// The rows of a job, read in batches: all at once for inline rows, one chunk at
/// a time for an upload.
struct RowSource {
    inline: Option<Vec<(Address, U256)>>,
    chunks: Option<Box<dyn Chunks>>,
    carry: Vec<u8>,
    line: usize,
    index: usize,
}

impl RowSource {
    async fn open(io: &Rc<dyn JobIo>, i: &MerkleInput) -> ApiResult<RowSource> {
        let mut src = RowSource {
            inline: None,
            chunks: None,
            carry: Vec::new(),
            line: 0,
            index: 0,
        };
        if let Some(rows) = &i.rows {
            let mut v = Vec::with_capacity(rows.len());
            for (n, r) in rows.iter().enumerate() {
                v.push(parse_row(&format!("rows[{n}]"), &r.address, &r.amount)?);
            }
            src.inline = Some(v);
        } else if let Some(id) = &i.upload_id {
            src.chunks = Some(io.open_upload(id).await?);
        }
        Ok(src)
    }

    fn parse_line(&mut self, raw: &[u8], out: &mut Vec<Parsed>) -> ApiResult<()> {
        self.line += 1;
        let line = String::from_utf8_lossy(raw);
        let line = line.trim();
        if line.is_empty() {
            return Ok(());
        }
        let bad = |why: &str| {
            ApiError::new(&errors::INVALID_CSV, format!("Line {}: {why}", self.line))
                .with("row", self.line as u64)
        };
        let mut parts = line.split(',').map(str::trim);
        let (Some(a), Some(v), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(bad("expected `address,amount`."));
        };
        // A header is only allowed as the first line.
        if self.line == 1 && !a.starts_with("0x") && !a.starts_with("0X") {
            return Ok(());
        }
        let (address, amount) = parse_row("csv", a, v).map_err(|e| bad(&e.message))?;
        if self.index >= MAX_ROWS {
            return Err(ApiError::new(
                &errors::TOO_MANY_ROWS,
                format!("A job takes at most {MAX_ROWS} rows."),
            ));
        }
        out.push((self.index, address, amount));
        self.index += 1;
        Ok(())
    }

    async fn next_batch(&mut self) -> ApiResult<Option<Vec<Parsed>>> {
        if let Some(rows) = self.inline.take() {
            let all: Vec<Parsed> = rows
                .into_iter()
                .enumerate()
                .map(|(i, (a, v))| (i, a, v))
                .collect();
            self.index = all.len();
            return Ok(Some(all));
        }
        let mut out = Vec::new();
        loop {
            let item = match self.chunks.as_mut() {
                Some(c) => c.next().await?,
                None => return Ok(None),
            };
            match item {
                Some(chunk) => {
                    self.carry.extend_from_slice(&chunk);
                    let mut start = 0;
                    let mut lines: Vec<Vec<u8>> = Vec::new();
                    while let Some(p) = self.carry[start..].iter().position(|b| *b == b'\n') {
                        lines.push(self.carry[start..start + p].to_vec());
                        start += p + 1;
                    }
                    self.carry.drain(..start);
                    for l in lines {
                        self.parse_line(&l, &mut out)?;
                    }
                    if !out.is_empty() {
                        return Ok(Some(out));
                    }
                }
                None => {
                    self.chunks = None;
                    let last = std::mem::take(&mut self.carry);
                    self.parse_line(&last, &mut out)?;
                    return Ok(if out.is_empty() { None } else { Some(out) });
                }
            }
        }
    }
}

async fn run(input: MerkleInput, _ctx: Ctx, io: Rc<dyn JobIo>) -> ApiResult<MerkleOutput> {
    // Pass 1: leaves, total and duplicate check.
    let mut leaves: Vec<B256> = Vec::new();
    let mut addresses: Vec<Address> = Vec::new();
    let mut total = U256::ZERO;
    let mut src = RowSource::open(&io, &input).await?;
    while let Some(batch) = src.next_batch().await? {
        for (_, a, v) in batch {
            leaves.push(leaf_hash(&a, &v));
            addresses.push(a);
            total = total.checked_add(v).ok_or_else(|| {
                ApiError::new(
                    &errors::MATH_OVERFLOW,
                    "The amounts add up to more than 256 bits.",
                )
            })?;
        }
    }
    let n = leaves.len();
    if n == 0 {
        return Err(ApiError::new(
            &errors::EMPTY_INPUT,
            "The input has no rows.",
        ));
    }
    addresses.sort_unstable();
    if let Some(w) = addresses.windows(2).find(|w| w[0] == w[1]) {
        return Err(ApiError::new(
            &errors::DUPLICATE_RECIPIENT,
            format!("{} appears more than once.", w[0].to_checksum(None)),
        ));
    }
    drop(addresses);
    io.progress(40).await;
    let tree = Tree::build(leaves);
    io.progress(50).await;

    // Pass 2: one line per row, in input order.
    let mut out = io.create_output("application/x-ndjson", "ndjson").await?;
    let mut src = RowSource::open(&io, &input).await?;
    let mut buf: Vec<u8> = Vec::new();
    let mut done = 0usize;
    while let Some(batch) = src.next_batch().await? {
        for (index, a, v) in batch {
            let leaf = leaf_hash(&a, &v);
            let proof = tree
                .proof(&leaf)
                .ok_or_else(|| ApiError::internal("a row of the second pass is not in the tree"))?;
            let line = json!({
                "index": index,
                "address": a.to_checksum(None),
                "amount": v.to_string(),
                "leaf": util::hex0x(leaf.as_slice()),
                "proof": proof.iter().map(|p| util::hex0x(p.as_slice())).collect::<Vec<_>>(),
            });
            buf.extend_from_slice(line.to_string().as_bytes());
            buf.push(b'\n');
            done += 1;
            if buf.len() >= FLUSH {
                out.write(&buf).await?;
                buf.clear();
            }
        }
        io.progress((50 + 50 * done / n).min(99) as u8).await;
    }
    if !buf.is_empty() {
        out.write(&buf).await?;
    }
    out.finish(done as u64).await?;
    let root = util::hex0x(tree.root().as_slice());
    Ok(MerkleOutput {
        summary: format!("Merkle root {root} for {n} recipients."),
        root,
        leaf_count: n as u64,
        total_amount: total.to_string(),
        leaf_encoding: "keccak256(keccak256(abi.encode(address, uint256)))".into(),
        result_format: "ndjson".into(),
    })
}

pub fn distribution_v1() -> Api {
    Api::builder::<MerkleInput, MerkleOutput>("evm.merkle.distribution", "1.0.0")
        .summary("Build a Merkle distribution with a proof for every wallet")
        .description("Builds an airdrop tree from `address,amount` rows (inline or a CSV upload of up to 500,000 rows) and writes the root and one proof per wallet to a result file. Leaves and pairs follow OpenZeppelin's StandardMerkleTree for address and uint256, so the proofs verify with MerkleProof.verify in a claim contract. Runs as a job: the call answers 202 with a job id, and the result is downloaded when the job has succeeded.")
        .errors(&[
            &errors::INVALID_ADDRESS,
            &errors::INVALID_NUMBER,
            &errors::EMPTY_INPUT,
            &errors::TOO_MANY_ROWS,
            &errors::INVALID_CSV,
            &errors::DUPLICATE_RECIPIENT,
            &errors::MATH_OVERFLOW,
        ])
        .vectors(include_str!("../../vectors/evm.merkle.distribution.v1.json"))
        .job(validate, run)
}

#[cfg(test)]
mod tests;
