//! The MCP logic against a fixture shaped like the generated `mcp.json`.

use fnchain_agents_core::tools::{self, GatewayReply};
use fnchain_agents_core::{McpData, Step, dispatch};
use serde_json::{Value, json};

fn data() -> McpData {
    McpData::parse(include_str!("fixture.json")).unwrap()
}

fn call(d: &McpData, tool: &str, args: Value) -> Value {
    let msg = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": tool, "arguments": args } });
    match dispatch(d, &msg) {
        Step::Done(Some(r)) => r["result"].clone(),
        other => panic!("{other:?}"),
    }
}

fn error_code(r: &Value) -> &str {
    r["structuredContent"]["code"].as_str().unwrap_or("")
}

#[test]
fn the_compiled_in_data_loads() {
    // The generated file is valid even before any API is live.
    let _ = McpData::get();
}

#[test]
fn initialize_negotiates_the_protocol_version() {
    let d = data();
    let init = |v: Value| match dispatch(
        &d,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": v } }),
    ) {
        Step::Done(Some(r)) => r["result"].clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(init(json!("2025-06-18"))["protocolVersion"], "2025-06-18");
    assert_eq!(init(json!("1999-01-01"))["protocolVersion"], "2025-11-25");
    let r = init(json!("2025-03-26"));
    assert_eq!(r["serverInfo"]["name"], "fnchain");
    assert_eq!(r["capabilities"]["tools"]["listChanged"], false);
}

#[test]
fn tools_list_is_exactly_four_in_order() {
    let d = data();
    let Step::Done(Some(r)) = dispatch(
        &d,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    ) else {
        panic!()
    };
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "list_resources",
            "list_resource_actions",
            "get_resource_action_schema",
            "invoke_resource_action"
        ]
    );
    for t in r["result"]["tools"].as_array().unwrap() {
        assert_eq!(t["inputSchema"]["type"], "object");
        assert!(t["description"].as_str().unwrap().len() > 40);
    }
    // The list never grows with the catalog.
    assert!(r.to_string().len() < 6_000);
}

#[test]
fn protocol_errors_and_notifications() {
    let d = data();
    assert_eq!(
        dispatch(
            &d,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        ),
        Step::Done(None)
    );
    let Step::Done(Some(r)) = dispatch(
        &d,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "prompts/list" }),
    ) else {
        panic!()
    };
    assert_eq!(r["error"]["code"], -32601);
    let Step::Done(Some(r)) = dispatch(&d, &json!({ "jsonrpc": "1.0", "id": 3, "method": "ping" }))
    else {
        panic!()
    };
    assert_eq!(r["error"]["code"], -32600);
    let Step::Done(Some(r)) = dispatch(&d, &json!([1])) else {
        panic!()
    };
    assert_eq!(r["error"]["code"], -32600);
    let Step::Done(Some(r)) = dispatch(
        &d,
        &json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "nope" } }),
    ) else {
        panic!()
    };
    assert_eq!(r["error"]["code"], -32602);
    let Step::Done(Some(r)) = dispatch(&d, &json!({ "jsonrpc": "2.0", "id": 5, "method": "ping" }))
    else {
        panic!()
    };
    assert_eq!(r["result"], json!({}));
}

#[test]
fn list_resources_all_chain_and_query() {
    let d = data();
    let all = call(&d, "list_resources", json!({}));
    let names: Vec<&str> = all["structuredContent"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["evm.tx", "evm.abi", "multi.tx"]);
    assert_eq!(all["structuredContent"]["resources"][0]["actions"], 2);
    assert!(all.get("isError").is_none());

    let evm = call(&d, "list_resources", json!({ "chain": "evm" }));
    assert_eq!(
        evm["structuredContent"]["resources"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let q = call(
        &d,
        "list_resources",
        json!({ "query": "decode a transaction" }),
    );
    let first = &q["structuredContent"]["resources"][0];
    assert_eq!(first["name"], "evm.tx");
    assert_eq!(first["matches"][0]["api_id"], "evm.tx.decode");

    let q = call(
        &d,
        "list_resources",
        json!({ "query": "encode abi", "chain": "evm" }),
    );
    assert_eq!(q["structuredContent"]["resources"][0]["name"], "evm.abi");
    let none = call(&d, "list_resources", json!({ "query": "zzzz" }));
    assert_eq!(
        none["structuredContent"]["resources"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(none["structuredContent"]["total"], 0);
    assert!(
        none["structuredContent"]["hint"]
            .as_str()
            .unwrap()
            .contains("Nothing matches")
    );
    let typo = call(
        &d,
        "list_resources",
        json!({ "query": "decod transactons" }),
    );
    assert_eq!(typo["structuredContent"]["resources"][0]["name"], "evm.tx");
    let paged = call(&d, "list_resources", json!({ "limit": 1, "offset": 1 }));
    assert_eq!(paged["structuredContent"]["total"], 3);
    assert_eq!(
        paged["structuredContent"]["resources"][0]["name"],
        "evm.abi"
    );
    assert_eq!(paged["structuredContent"]["next_offset"], 2);
    let alias = call(&d, "list_resources", json!({ "chain": "Ethereum" }));
    assert_eq!(alias["structuredContent"]["total"], 2);
    let bad_chain = call(&d, "list_resources", json!({ "chain": "dogecoin" }));
    assert_eq!(bad_chain["structuredContent"]["field"], "chain");
    let bad = call(&d, "list_resources", json!({ "query": 5 }));
    assert_eq!(bad["isError"], true);
    assert_eq!(error_code(&bad), "agents.invalid_arguments");
}

#[test]
fn list_actions_and_unknown_resource() {
    let d = data();
    let r = call(&d, "list_resource_actions", json!({ "resource": "evm.tx" }));
    let a = &r["structuredContent"]["actions"];
    assert_eq!(a[0]["api_id"], "evm.tx.decode");
    assert_eq!(a[0]["default_version"], 2);
    assert_eq!(a[0]["versions"], json!([1, 2]));
    assert_eq!(a[1]["tier"], "light");
    assert_eq!(a[1]["credits"], "0.005");
    let miss = call(
        &d,
        "list_resource_actions",
        json!({ "resource": "evm.txs" }),
    );
    assert_eq!(miss["isError"], true);
    assert_eq!(error_code(&miss), "agents.unknown_resource");
    assert_eq!(miss["structuredContent"]["did_you_mean"][0], "evm.tx");
    assert_eq!(
        error_code(&call(&d, "list_resource_actions", json!({}))),
        "agents.invalid_arguments"
    );
}

#[test]
fn schema_resolves_versions() {
    let d = data();
    let s = call(
        &d,
        "get_resource_action_schema",
        json!({ "resource": "evm.tx", "action": "decode" }),
    );
    let s = &s["structuredContent"];
    assert_eq!(s["major"], 2);
    assert_eq!(s["endpoint"], "POST /v1/evm/tx/decode");
    assert_eq!(s["input_schema"]["required"], json!(["tx"]));
    assert_eq!(s["errors"], json!(["evm.invalid_hex"]));
    assert_eq!(s["example"]["input"]["tx"], "0x02");

    let v1 = call(
        &d,
        "get_resource_action_schema",
        json!({ "resource": "evm.tx", "action": "decode", "version": "v1" }),
    );
    assert_eq!(v1["structuredContent"]["version"], "1.4.0");
    assert_eq!(v1["structuredContent"]["sunset_at"], "2027-06-01");
    let v1n = call(
        &d,
        "get_resource_action_schema",
        json!({ "resource": "evm.tx", "action": "decode", "version": 1 }),
    );
    assert_eq!(v1n["structuredContent"]["major"], 1);

    let no = call(
        &d,
        "get_resource_action_schema",
        json!({ "resource": "evm.tx", "action": "decode", "version": 9 }),
    );
    assert_eq!(error_code(&no), "agents.unknown_version");
    let no = call(
        &d,
        "get_resource_action_schema",
        json!({ "resource": "evm.tx", "action": "nope" }),
    );
    assert_eq!(error_code(&no), "agents.unknown_action");
    let no = call(
        &d,
        "get_resource_action_schema",
        json!({ "resource": "evm.tx", "action": "decode", "version": "x" }),
    );
    assert_eq!(error_code(&no), "agents.invalid_arguments");
}

fn plan(d: &McpData, args: Value) -> Result<tools::InvokePlan, Value> {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "invoke_resource_action", "arguments": args } });
    match dispatch(d, &msg) {
        Step::Invoke { plan, .. } => Ok(plan),
        Step::Done(Some(r)) => Err(r["result"].clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn invoke_plans_a_normal_api_call() {
    let d = data();
    let p = plan(
        &d,
        json!({ "resource": "evm.tx", "action": "decode", "payload": { "tx": "0x02" } }),
    )
    .unwrap();
    assert_eq!(
        (p.method.as_str(), p.path.as_str(), p.version.clone()),
        ("POST", "/v1/evm/tx/decode", None)
    );
    assert_eq!(p.body, Some(json!({ "tx": "0x02" })));

    let p = plan(
        &d,
        json!({ "resource": "evm.tx", "action": "decode", "payload": {}, "version": "1.0.0" }),
    )
    .unwrap();
    assert_eq!(p.version.as_deref(), Some("1"));

    let p = plan(&d, json!({ "resource": "multi.tx", "action": "build", "payload": { "chain": "solana", "to": "x" } })).unwrap();
    assert_eq!(p.path, "/v1/solana/tx/build");
    let e = plan(
        &d,
        json!({ "resource": "multi.tx", "action": "build", "payload": { "chain": "../admin" } }),
    )
    .unwrap_err();
    assert_eq!(error_code(&e), "agents.invalid_arguments");
    assert_eq!(e["structuredContent"]["field"], "payload.chain");

    let p = plan(&d, json!({ "resource": "multi.tx", "action": "lookup", "payload": { "hash": "0xa b", "n": 3, "skip": { "x": 1 } } })).unwrap();
    assert_eq!(p.method, "GET");
    assert_eq!(p.body, None);
    assert!(p.path.starts_with("/v1/multi/tx/lookup?"));
    assert!(p.path.contains("hash=0xa%20b") && p.path.contains("n=3") && !p.path.contains("skip"));

    for bad in [
        json!({ "resource": "evm.tx", "action": "decode", "payload": [1] }),
        json!({ "resource": "nope", "action": "decode", "payload": {} }),
        json!({ "resource": "evm.tx", "action": "decode", "payload": {}, "version": 7 }),
    ] {
        let e = plan(&d, bad).unwrap_err();
        assert_eq!(e["isError"], true);
    }
}

#[test]
fn invoke_result_carries_summary_meta_and_errors() {
    let d = data();
    let p = plan(
        &d,
        json!({ "resource": "evm.tx", "action": "decode", "payload": { "tx": "0x02" } }),
    )
    .unwrap();
    let ok = GatewayReply {
        status: 200,
        body: json!({ "summary": "Type 2 transfer of 1 ETH", "type": 2 }),
        request_id: Some("req_1".into()),
        api_version: Some("evm.tx.decode@2.1.0".into()),
        credits_used: Some("0.001".into()),
        credits_remaining: Some("2999.995".into()),
        feedback_url: Some("https://api.example/v1/feedback/fb.x".into()),
        ..GatewayReply::default()
    };
    let r = tools::invoke_result(&p, &ok);
    assert!(r.get("isError").is_none());
    assert_eq!(r["content"][0]["text"], "Type 2 transfer of 1 ETH");
    assert_eq!(r["structuredContent"]["type"], 2);
    assert_eq!(
        r["_meta"]["feedback_url"],
        "https://api.example/v1/feedback/fb.x"
    );
    assert_eq!(r["_meta"]["credits_used"], "0.001");
    assert_eq!(r["_meta"]["credits_remaining"], "2999.995");
    assert_eq!(r["_meta"]["api_version"], "evm.tx.decode@2.1.0");

    let no_summary = GatewayReply {
        status: 200,
        body: json!({ "type": 2 }),
        ..GatewayReply::default()
    };
    assert_eq!(
        tools::invoke_result(&p, &no_summary)["content"][0]["text"],
        r#"{"type":2}"#
    );

    let fail = GatewayReply {
        status: 402,
        body: json!({ "error": { "type": "insufficient_credits", "code": "insufficient_credits", "message": "Not enough credits.",
            "fix": "Open pay_url.", "pay_url": "https://pay/x", "feedback_url": "https://api.example/v1/feedback/fb.y" } }),
        credits_used: Some("0".into()),
        ..GatewayReply::default()
    };
    let r = tools::invoke_result(&p, &fail);
    assert_eq!(r["isError"], true);
    assert_eq!(r["structuredContent"]["pay_url"], "https://pay/x");
    assert_eq!(
        r["_meta"]["feedback_url"],
        "https://api.example/v1/feedback/fb.y"
    );
    assert_eq!(r["_meta"]["credits_used"], "0");
    assert!(
        r["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Open pay_url.")
    );

    let junk = GatewayReply {
        status: 502,
        body: json!({ "raw": "bad gateway" }),
        ..GatewayReply::default()
    };
    let r = tools::invoke_result(&p, &junk);
    assert_eq!(r["isError"], true);
    assert_eq!(r["structuredContent"]["code"], "upstream_unavailable");
}

#[test]
fn list_resources_text_is_compact_and_complete() {
    let d = data();
    let r = call(
        &d,
        "list_resources",
        json!({ "query": "decode a transaction" }),
    );
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("- evm.tx: decode (Decode a raw EVM transaction)"),
        "{text}"
    );
    assert!(text.contains("get_resource_action_schema"));
    assert!(text.len() < r["structuredContent"].to_string().len());
    let none = call(&d, "list_resources", json!({ "query": "zzzz" }));
    assert!(
        none["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Nothing matches")
    );
}
