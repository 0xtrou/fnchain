use super::*;
use fnchain_shared_engine::{MemIo, Rpc};
use futures::future::LocalBoxFuture;
use std::cell::RefCell;

/// A node with a fixed set of logs that refuses ranges wider than `max_span`.
struct Node {
    logs: Vec<Value>,
    max_span: u64,
    calls: Rc<RefCell<Vec<(u64, u64)>>>,
    head: u64,
}

fn quantity(v: &Value) -> u64 {
    u64::from_str_radix(v.as_str().unwrap().trim_start_matches("0x"), 16).unwrap()
}

impl Rpc for Node {
    fn call(
        &self,
        _: String,
        method: String,
        p: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let out = if method == "eth_blockNumber" {
            Ok(json!(format!("0x{:x}", self.head)))
        } else {
            let (from, to) = (quantity(&p[0]["fromBlock"]), quantity(&p[0]["toBlock"]));
            self.calls.borrow_mut().push((from, to));
            if to - from + 1 > self.max_span {
                Err(ApiError::upstream(
                    "evm:1 eth_getLogs: query returned more than 10000 results",
                ))
            } else {
                Ok(Value::Array(
                    self.logs
                        .iter()
                        .filter(|l| (from..=to).contains(&quantity(&l["blockNumber"])))
                        .cloned()
                        .collect(),
                ))
            }
        };
        Box::pin(async move { out })
    }
}

fn transfer_log(block: u64, index: u64, value: u64, removed: bool) -> Value {
    let topic = |a: u8| format!("0x{}{:02x}", "00".repeat(31), a);
    json!({
        "address": "0x00000000000000000000000000000000000000aa",
        "topics": [
            "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef",
            topic(1), topic(2)
        ],
        "data": format!("0x{:064x}", value),
        "blockNumber": format!("0x{block:x}"),
        "blockHash": format!("0x{}", "ab".repeat(32)),
        "transactionHash": format!("0x{}", "cd".repeat(32)),
        "transactionIndex": "0x0",
        "logIndex": format!("0x{index:x}"),
        "removed": removed,
    })
}

fn input(from: u64, to: Option<u64>, chunk: u64) -> ExportInput {
    ExportInput {
        network: "evm:1".into(),
        addresses: vec!["0x00000000000000000000000000000000000000aa".into()],
        event: "Transfer(address indexed from, address indexed to, uint256 value)".into(),
        from_block: from,
        to_block: to,
        format: Some(Format::Ndjson),
        chunk_blocks: Some(chunk),
    }
}

fn export(node: Node, i: ExportInput) -> (ApiResult<ExportOutput>, MemIo) {
    let io = MemIo::new();
    let ctx = Ctx::new("r", Rc::new(node));
    let out = futures::executor::block_on(run(i, ctx, Rc::new(io.clone())));
    (out, io)
}

type Spans = Rc<RefCell<Vec<(u64, u64)>>>;

fn node(logs: Vec<Value>, max_span: u64) -> (Node, Spans) {
    let calls = Rc::new(RefCell::new(Vec::new()));
    (
        Node {
            logs,
            max_span,
            calls: calls.clone(),
            head: 100,
        },
        calls,
    )
}

#[test]
fn a_refusing_node_is_asked_again_with_fewer_blocks() {
    let logs: Vec<Value> = (1..=20)
        .map(|b| transfer_log(b, 0, b * 10, false))
        .collect();
    let (n, calls) = node(logs, 3);
    let (out, io) = export(n, input(1, Some(20), 20));
    let out = out.unwrap();
    assert_eq!(out.logs, 20);
    // 1-20 refused, 1-10 refused, 1-5 refused, 1-2 answered, then the rest in pieces of 2.
    let c = calls.borrow();
    assert_eq!(c[0], (1, 20));
    assert_eq!(c[1], (1, 10));
    assert_eq!(c[2], (1, 5));
    assert!(c.iter().all(|(f, t)| t >= f));
    let values: Vec<String> = String::from_utf8(io.file().unwrap().bytes)
        .unwrap()
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["value"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        values,
        (1..=20).map(|b| (b * 10).to_string()).collect::<Vec<_>>()
    );
}

#[test]
fn a_node_that_refuses_one_block_ends_the_export() {
    let (n, _) = node(vec![], 0);
    let (out, _) = export(n, input(5, Some(9), 1));
    assert_eq!(out.unwrap_err().code(), "evm.range_too_dense");
}

#[test]
fn too_many_requests_end_the_export() {
    let (n, _) = node(vec![], 10_000);
    let (out, _) = export(n, input(0, Some(MAX_REQUESTS as u64 + 5), 1));
    assert_eq!(out.unwrap_err().code(), "evm.range_too_dense");
}

#[test]
fn reorged_logs_are_left_out() {
    let (n, _) = node(
        vec![transfer_log(3, 0, 1, false), transfer_log(3, 1, 2, true)],
        100,
    );
    let (out, _) = export(n, input(1, Some(10), 100));
    assert_eq!(out.unwrap().logs, 1);
}

#[test]
fn the_latest_block_is_asked_from_the_node() {
    let (n, _) = node(vec![transfer_log(99, 0, 1, false)], 100_000);
    let (out, _) = export(n, input(90, None, 100));
    let out = out.unwrap();
    assert_eq!((out.to_block, out.logs), (100, 1));
    let (n, _) = node(vec![], 100_000);
    let (out, _) = export(n, input(101, None, 100));
    assert_eq!(out.unwrap_err().code(), "evm.range_too_large");
}

#[test]
fn a_log_that_does_not_match_the_event_is_an_upstream_error() {
    let mut bad = transfer_log(3, 0, 1, false);
    bad["data"] = json!("0x01");
    let (n, _) = node(vec![bad], 100);
    let (out, _) = export(n, input(1, Some(10), 100));
    assert_eq!(out.unwrap_err().code(), "upstream_unavailable");
}

#[test]
fn only_the_declared_filter_is_sent() {
    let p = plan(&input(1, Some(2), 10)).unwrap();
    let f = filter(&p, 255, 256);
    assert_eq!(f[0]["fromBlock"], "0xff");
    assert_eq!(f[0]["toBlock"], "0x100");
    assert_eq!(
        f[0]["address"],
        json!(["0x00000000000000000000000000000000000000aa"])
    );
    assert_eq!(
        f[0]["topics"],
        json!(["0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef"])
    );
}

#[test]
fn unnamed_parameters_get_column_names() {
    let mut i = input(1, Some(2), 10);
    i.event = "Transfer(address indexed, address indexed, uint256)".into();
    let p = plan(&i).unwrap();
    assert_eq!(
        p.columns().columns[6..],
        ["arg0".to_string(), "arg1".to_string(), "arg2".to_string()]
    );
}

#[test]
fn csv_fields_are_quoted_when_needed() {
    assert_eq!(csv_field("plain"), "plain");
    assert_eq!(csv_field("a,b"), "\"a,b\"");
    assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(csv_field("two\nlines"), "\"two\nlines\"");
}
