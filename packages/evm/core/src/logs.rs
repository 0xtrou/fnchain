//! `evm.logs.export`: the logs of one event over a block range, decoded into a
//! CSV or NDJSON dataset. The node is reached only through `Ctx::rpc`
//! (`eth_blockNumber`, `eth_getLogs`), so any provider works, and the golden
//! vectors replay recorded answers.
//!
//! The range is read in chunks. A node that refuses a chunk as too large or too
//! dense is asked again with half the blocks, down to a single block.

use crate::{errors, util};
use alloy_dyn_abi::{DynSolValue, EventExt};
use alloy_json_abi::Event;
use alloy_primitives::{Address, B256};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::{Api, Ctx, JobIo, JobPlan};
use std::rc::Rc;

/// Most blocks one export covers.
pub const MAX_SPAN: u64 = 5_000_000;
/// Most `eth_getLogs` requests one export makes (a Worker invocation allows about a thousand subrequests).
pub const MAX_REQUESTS: u32 = 800;
/// Most logs one export holds.
pub const MAX_LOGS: u64 = 2_000_000;
const DEFAULT_CHUNK: u64 = 2_000;
const MAX_ADDRESSES: usize = 20;
const FLUSH: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Csv,
    Ndjson,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportInput {
    /// Network: `evm:<chain id>`, for example `evm:1`. The node comes from the platform's configuration.
    pub network: String,
    /// One to 20 contract addresses that emit the event.
    pub addresses: Vec<String>,
    /// The event with parameter names and `indexed` marks, for example `Transfer(address indexed from, address indexed to, uint256 value)`. Anonymous events are not supported.
    pub event: String,
    pub from_block: u64,
    /// Last block, included. Default: the latest block.
    #[serde(default)]
    pub to_block: Option<u64>,
    /// `csv` (default) or `ndjson`.
    #[serde(default)]
    pub format: Option<Format>,
    /// Blocks asked from the node per request, 1 to 100,000. Default 2,000. It is reduced automatically when the node refuses a chunk.
    #[serde(default)]
    pub chunk_blocks: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExportOutput {
    pub network: String,
    /// The event as the node sees it, without names: `Transfer(address,address,uint256)`.
    pub event_signature: String,
    /// topic0 of the event.
    pub topic0: String,
    pub from_block: u64,
    pub to_block: u64,
    /// Number of logs in the dataset.
    pub logs: u64,
    /// Node requests made.
    pub requests: u32,
    /// Columns of the dataset, in order.
    pub columns: Vec<String>,
    pub result_format: String,
    pub summary: String,
}

struct Plan {
    event: Event,
    topic0: B256,
    addresses: Vec<Address>,
    format: Format,
    chunk: u64,
}

fn plan(i: &ExportInput) -> ApiResult<Plan> {
    let bad_event = |why: String| ApiError::new(&errors::INVALID_EVENT, why).with_field("event");
    let event: Event = i
        .event
        .trim()
        .trim_start_matches("event ")
        .parse()
        .map_err(|e| bad_event(format!("Could not parse the event: {e}")))?;
    if event.anonymous || i.event.contains("anonymous") {
        return Err(bad_event("Anonymous events are not supported.".into()));
    }
    // A decoded event needs a column per parameter, so names must be unique.
    let mut names: Vec<String> = Vec::new();
    for (n, p) in event.inputs.iter().enumerate() {
        let name = if p.name.is_empty() {
            format!("arg{n}")
        } else {
            p.name.clone()
        };
        if names.contains(&name) || RESERVED.contains(&name.as_str()) {
            return Err(bad_event(format!(
                "Parameter name `{name}` is repeated or reserved."
            )));
        }
        names.push(name);
    }
    if i.addresses.is_empty() || i.addresses.len() > MAX_ADDRESSES {
        return Err(ApiError::invalid(
            "addresses",
            format!("Send 1 to {MAX_ADDRESSES} addresses."),
        ));
    }
    let mut addresses = Vec::new();
    for (n, a) in i.addresses.iter().enumerate() {
        addresses.push(util::address(&format!("addresses[{n}]"), a)?);
    }
    if !snapfzz_shared_core::networks::is_allowed(&i.network) {
        return Err(ApiError::invalid(
            "network",
            "This network is not supported.",
        ));
    }
    if let Some(to) = i.to_block {
        check_span(i.from_block, to)?;
    }
    let chunk = i.chunk_blocks.unwrap_or(DEFAULT_CHUNK);
    if !(1..=100_000).contains(&chunk) {
        return Err(ApiError::invalid("chunk_blocks", "Between 1 and 100000."));
    }
    Ok(Plan {
        topic0: event.selector(),
        event,
        addresses,
        format: i.format.unwrap_or(Format::Csv),
        chunk,
    })
}

const RESERVED: [&str; 6] = [
    "block_number",
    "block_hash",
    "tx_hash",
    "tx_index",
    "log_index",
    "address",
];

fn check_span(from: u64, to: u64) -> ApiResult<()> {
    if to < from || to - from >= MAX_SPAN {
        return Err(ApiError::new(
            &errors::RANGE_TOO_LARGE,
            format!(
                "`to_block` must be at least `from_block`, and the range at most {MAX_SPAN} blocks."
            ),
        )
        .with_field("to_block"));
    }
    Ok(())
}

fn validate(i: &ExportInput) -> ApiResult<JobPlan> {
    plan(i)?;
    Ok(JobPlan {
        units: i
            .to_block
            .map_or(0, |to| (to.saturating_sub(i.from_block) + 1) as i64),
        uploads: Vec::new(),
    })
}

fn hex_u64(v: &Value, what: &str) -> ApiResult<u64> {
    v.as_str()
        .and_then(|s| s.strip_prefix("0x"))
        .and_then(|h| u64::from_str_radix(h, 16).ok())
        .ok_or_else(|| ApiError::upstream(format!("node sent an invalid {what}")))
}

fn hex_bytes(v: &Value, what: &str) -> ApiResult<Vec<u8>> {
    v.as_str()
        .and_then(|s| alloy_primitives::hex::decode(s).ok())
        .ok_or_else(|| ApiError::upstream(format!("node sent an invalid {what}")))
}

/// A node refusing a chunk for its size: worth asking again with fewer blocks.
fn is_range_error(e: &ApiError) -> bool {
    let m = e.message.to_ascii_lowercase();
    [
        "range",
        "limit",
        "too many",
        "more than",
        "exceed",
        "too large",
        "response size",
        "query returned",
        "10000",
    ]
    .iter()
    .any(|k| m.contains(k))
}

fn text(v: &DynSolValue) -> String {
    match v {
        DynSolValue::Bool(b) => b.to_string(),
        DynSolValue::Int(i, _) => i.to_string(),
        DynSolValue::Uint(u, _) => u.to_string(),
        DynSolValue::FixedBytes(w, n) => util::hex0x(&w[..*n]),
        DynSolValue::Address(a) => a.to_checksum(None),
        DynSolValue::Function(f) => util::hex0x(f.as_slice()),
        DynSolValue::Bytes(b) => util::hex0x(b),
        DynSolValue::String(s) => s.clone(),
        DynSolValue::Array(_)
        | DynSolValue::FixedArray(_)
        | DynSolValue::Tuple(_)
        | DynSolValue::CustomStruct { .. } => json_of(v).to_string(),
    }
}

/// Nested values keep their JSON shape; integers stay strings.
fn json_of(v: &DynSolValue) -> Value {
    match v {
        DynSolValue::Bool(b) => json!(b),
        DynSolValue::Array(a) | DynSolValue::FixedArray(a) | DynSolValue::Tuple(a) => {
            Value::Array(a.iter().map(json_of).collect())
        }
        DynSolValue::CustomStruct { tuple, .. } => {
            Value::Array(tuple.iter().map(json_of).collect())
        }
        other => Value::String(text(other)),
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

struct Decoded {
    columns: Vec<String>,
}

impl Plan {
    fn columns(&self) -> Decoded {
        let mut columns: Vec<String> = RESERVED.iter().map(|s| (*s).to_string()).collect();
        for (n, p) in self.event.inputs.iter().enumerate() {
            columns.push(if p.name.is_empty() {
                format!("arg{n}")
            } else {
                p.name.clone()
            });
        }
        Decoded { columns }
    }

    /// One log as the values of every column.
    fn row(&self, log: &Value) -> ApiResult<Vec<Value>> {
        let get = |k: &str| log.get(k).unwrap_or(&Value::Null);
        let topics: Vec<B256> = get("topics")
            .as_array()
            .ok_or_else(|| ApiError::upstream("node sent a log without topics"))?
            .iter()
            .map(|t| {
                let b = hex_bytes(t, "topic")?;
                (b.len() == 32)
                    .then(|| B256::from_slice(&b))
                    .ok_or_else(|| ApiError::upstream("node sent a topic that is not 32 bytes"))
            })
            .collect::<ApiResult<_>>()?;
        let data = hex_bytes(get("data"), "data")?;
        let decoded = self
            .event
            .decode_log_parts(topics, &data)
            .map_err(|e| ApiError::upstream(format!("a log does not match the event: {e}")))?;
        let mut row = vec![
            json!(hex_u64(get("blockNumber"), "block number")?),
            get("blockHash").clone(),
            get("transactionHash").clone(),
            json!(hex_u64(get("transactionIndex"), "transaction index")?),
            json!(hex_u64(get("logIndex"), "log index")?),
            Value::String(
                get("address")
                    .as_str()
                    .and_then(|a| a.parse::<Address>().ok())
                    .map(|a| a.to_checksum(None))
                    .ok_or_else(|| ApiError::upstream("node sent an invalid address"))?,
            ),
        ];
        let (mut indexed, mut body) = (decoded.indexed.into_iter(), decoded.body.into_iter());
        for p in &self.event.inputs {
            let v = if p.indexed {
                indexed.next()
            } else {
                body.next()
            };
            let v = v.ok_or_else(|| ApiError::upstream("a log has too few values"))?;
            row.push(match &v {
                DynSolValue::Bool(b) => json!(b),
                DynSolValue::Array(_)
                | DynSolValue::FixedArray(_)
                | DynSolValue::Tuple(_)
                | DynSolValue::CustomStruct { .. } => json_of(&v),
                other => Value::String(text(other)),
            });
        }
        Ok(row)
    }

    fn line(&self, cols: &[String], row: &[Value]) -> String {
        match self.format {
            Format::Ndjson => {
                let mut m = serde_json::Map::new();
                for (c, v) in cols.iter().zip(row) {
                    m.insert(c.clone(), v.clone());
                }
                format!("{}\n", Value::Object(m))
            }
            Format::Csv => {
                let cells: Vec<String> = row
                    .iter()
                    .map(|v| match v {
                        Value::String(s) => csv_field(s),
                        other => csv_field(&other.to_string()),
                    })
                    .collect();
                format!("{}\n", cells.join(","))
            }
        }
    }
}

fn filter(p: &Plan, from: u64, to: u64) -> Value {
    json!([{
        "fromBlock": format!("0x{from:x}"),
        "toBlock": format!("0x{to:x}"),
        "address": p.addresses.iter().map(|a| a.to_checksum(None).to_lowercase()).collect::<Vec<_>>(),
        "topics": [util::hex0x(p.topic0.as_slice())],
    }])
}

async fn run(input: ExportInput, ctx: Ctx, io: Rc<dyn JobIo>) -> ApiResult<ExportOutput> {
    let p = plan(&input)?;
    let to = match input.to_block {
        Some(t) => t,
        None => {
            let latest = ctx
                .rpc(&input.network, "eth_blockNumber", json!([]))
                .await?;
            let t = hex_u64(&latest, "block number")?;
            check_span(input.from_block, t)?;
            t
        }
    };
    let from = input.from_block;
    let cols = p.columns().columns;
    let mut out = io
        .create_output(
            match p.format {
                Format::Csv => "text/csv",
                Format::Ndjson => "application/x-ndjson",
            },
            match p.format {
                Format::Csv => "csv",
                Format::Ndjson => "ndjson",
            },
        )
        .await?;
    let mut buf = String::new();
    if p.format == Format::Csv {
        buf += &format!(
            "{}\n",
            cols.iter()
                .map(|c| csv_field(c))
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    let (mut cursor, mut chunk, mut requests, mut logs) = (from, p.chunk, 0u32, 0u64);
    while cursor <= to {
        let end = (cursor + chunk - 1).min(to);
        if requests >= MAX_REQUESTS {
            return Err(ApiError::new(
                &errors::RANGE_TOO_DENSE,
                format!(
                    "The export needs more than {MAX_REQUESTS} node requests; export a shorter range."
                ),
            ));
        }
        requests += 1;
        let answer = ctx
            .rpc(&input.network, "eth_getLogs", filter(&p, cursor, end))
            .await;
        let found = match answer {
            Ok(v) => v,
            Err(e) if is_range_error(&e) && chunk > 1 => {
                chunk = (end - cursor).div_ceil(2).max(1);
                continue;
            }
            Err(e) if is_range_error(&e) => {
                return Err(ApiError::new(
                    &errors::RANGE_TOO_DENSE,
                    format!("The node refuses block {cursor}: {}", e.message),
                ));
            }
            Err(e) => return Err(e),
        };
        let list = found
            .as_array()
            .ok_or_else(|| ApiError::upstream("eth_getLogs did not return a list"))?;
        for log in list {
            if log.get("removed").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            logs += 1;
            if logs > MAX_LOGS {
                return Err(ApiError::new(
                    &errors::EXPORT_TOO_LARGE,
                    format!("The export passed {MAX_LOGS} logs by block {end}."),
                ));
            }
            buf += &p.line(&cols, &p.row(log)?);
            if buf.len() >= FLUSH {
                out.write(buf.as_bytes()).await?;
                buf.clear();
            }
        }
        cursor = end + 1;
        io.progress((100 * (cursor - from) / (to - from + 1)).min(99) as u8)
            .await;
    }
    out.write(buf.as_bytes()).await?;
    out.finish(logs).await?;
    let signature = p.event.signature();
    Ok(ExportOutput {
        network: input.network,
        topic0: util::hex0x(p.topic0.as_slice()),
        summary: format!(
            "Exported {logs} {} logs from blocks {from} to {to}.",
            p.event.name
        ),
        event_signature: signature,
        from_block: from,
        to_block: to,
        logs,
        requests,
        columns: cols,
        result_format: match p.format {
            Format::Csv => "csv".into(),
            Format::Ndjson => "ndjson".into(),
        },
    })
}

pub fn export_v1() -> Api {
    Api::builder::<ExportInput, ExportOutput>("evm.logs.export", "1.0.0")
        .summary("Export the decoded logs of an event to a dataset")
        .description("Reads the logs of one event from one to twenty contracts over a block range (up to 5,000,000 blocks and 2,000,000 logs), decodes them with the event you give, and writes a CSV or NDJSON dataset with block, transaction and log position and one column per parameter. Integers are decimal strings. Indexed `string`, `bytes` and array parameters are stored by the contract as hashes, so they appear as the 32-byte hash. The node is the platform's configured provider for the network. Runs as a job: the call answers 202 with a job id.")
        .errors(&[
            &errors::INVALID_EVENT,
            &errors::INVALID_ADDRESS,
            &errors::RANGE_TOO_LARGE,
            &errors::RANGE_TOO_DENSE,
            &errors::EXPORT_TOO_LARGE,
        ])
        .vectors(include_str!("../../vectors/evm.logs.export.v1.json"))
        .job(validate, run)
}

#[cfg(test)]
mod tests;
