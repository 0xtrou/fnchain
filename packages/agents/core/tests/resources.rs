//! Resources, the `fnchain` skill and tool results as mcpfs reads them (ADR-034).

use fnchain_agents_core::tools::{self, GatewayReply};
use fnchain_agents_core::{McpData, Step, dispatch, resources, skills};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn data() -> McpData {
    McpData::parse(include_str!("fixture.json")).unwrap()
}

fn rpc(d: &McpData, method: &str, params: Value) -> Value {
    let msg = json!({ "jsonrpc": "2.0", "id": 9, "method": method, "params": params });
    match dispatch(d, &msg) {
        Step::Done(Some(r)) => r,
        other => panic!("{other:?}"),
    }
}

fn uris(page: &Value) -> Vec<String> {
    page["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["uri"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn initialize_declares_resources_and_an_explicit_skills_setting() {
    let r = rpc(
        &data(),
        "initialize",
        json!({ "protocolVersion": "2025-11-25" }),
    );
    let caps = &r["result"]["capabilities"];
    assert!(caps["resources"].is_object());
    let skills = &caps["extensions"]["io.modelcontextprotocol/skills"];
    // mcpfs panics on an empty settings object (ADR-034, known client issues).
    assert!(skills.as_object().is_some_and(|o| !o.is_empty()));
    assert_eq!(skills["directoryRead"], false);
}

#[test]
fn server_discover_is_method_not_found_at_once() {
    let r = rpc(&data(), "server/discover", json!({}));
    assert_eq!(r["error"]["code"], -32601);
}

#[test]
fn resources_list_pages_with_string_cursors() {
    let d = data();
    let every = uris(&resources::list(&d, None, 1000).unwrap());
    // 3 documents + 5 APIs + 2 skill files.
    assert_eq!(every.len(), 10);
    let mut seen = Vec::new();
    let mut cursor: Option<Value> = None;
    loop {
        let page = resources::list(&d, cursor.as_ref(), 3).unwrap();
        assert!(page["resources"].as_array().unwrap().len() <= 3);
        seen.extend(uris(&page));
        match page.get("nextCursor") {
            Some(c) => {
                assert!(c.is_string(), "cursor must be a string: {c}");
                cursor = Some(c.clone());
            }
            None => break,
        }
    }
    assert_eq!(seen, every);
    for bad in [json!(3), json!("x"), json!("0"), json!("999")] {
        let e = resources::list(&d, Some(&bad), 3).unwrap_err();
        assert_eq!(e.code(), "agents.invalid_cursor");
    }
    let r = rpc(&d, "resources/list", json!({ "cursor": 3 }));
    assert_eq!(r["error"]["code"], -32602);
    assert_eq!(r["error"]["data"]["error"]["code"], "agents.invalid_cursor");
}

#[test]
fn every_listing_has_mime_and_exact_size() {
    let d = data();
    let page = rpc(&d, "resources/list", json!({}));
    for entry in page["result"]["resources"].as_array().unwrap() {
        let uri = entry["uri"].as_str().unwrap();
        assert_eq!(entry["mimeType"], "text/markdown");
        let read = rpc(&d, "resources/read", json!({ "uri": uri }));
        let text = read["result"]["contents"][0]["text"].as_str().unwrap();
        assert_eq!(entry["size"], text.len(), "{uri}");
        assert_eq!(read["result"]["contents"][0]["mimeType"], "text/markdown");
        assert_eq!(read["result"]["ttlMs"], resources::TTL_MS);
    }
}

#[test]
fn compiled_in_resources_stay_small() {
    for doc in resources::all(McpData::get()) {
        assert!(
            doc.text.len() <= resources::MAX_BYTES,
            "{} is {} bytes",
            doc.uri,
            doc.text.len()
        );
    }
}

#[test]
fn read_an_api_page() {
    let d = data();
    let r = rpc(
        &d,
        "resources/read",
        json!({ "uri": "fnchain://api/evm.tx.decode" }),
    );
    let c = &r["result"]["contents"][0];
    assert_eq!(c["uri"], "fnchain://api/evm.tx.decode");
    let text = c["text"].as_str().unwrap();
    assert!(text.starts_with("# evm.tx.decode\n"));
    assert!(text.contains("- Endpoint: `POST /v1/evm/tx/decode`"));
    assert!(text.contains("## Input schema"));
    assert!(text.contains("resource `evm.tx`, action `decode`"));
}

#[test]
fn the_real_catalog_pages_carry_credits_and_examples() {
    let d = McpData::get();
    let Some(a) = d.resources.iter().flat_map(|r| &r.actions).next() else {
        return;
    };
    let page = resources::read(d, &format!("fnchain://api/{}", a.api_id)).unwrap();
    let text = page["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("credits per call") || text.contains("quoted per call"));
    assert!(text.contains("## Example"));
    let catalog = resources::read(d, "fnchain://catalog").unwrap();
    assert!(
        catalog["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains(&a.api_id)
    );
    let errors = resources::read(d, "fnchain://errors").unwrap();
    assert!(
        errors["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("`agents.unknown_uri`")
    );
    let pricing = resources::read(d, "fnchain://pricing").unwrap();
    assert!(
        pricing["contents"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("# Pricing")
    );
}

#[test]
fn unknown_uri_is_a_registered_error() {
    let d = data();
    for uri in [
        "fnchain://api/evm.nope",
        "fnchain://other",
        "skill://fnchain/missing.md",
    ] {
        let r = rpc(&d, "resources/read", json!({ "uri": uri }));
        assert_eq!(r["error"]["code"], -32002);
        assert_eq!(r["error"]["data"]["uri"], uri);
        assert_eq!(r["error"]["data"]["error"]["code"], "agents.unknown_uri");
        assert_eq!(r["error"]["data"]["error"]["type"], "not_found");
    }
    let r = rpc(&d, "resources/read", json!({}));
    assert_eq!(r["error"]["code"], -32602);
}

#[test]
fn templates_list_the_api_pages() {
    let r = rpc(&data(), "resources/templates/list", json!({}));
    assert_eq!(
        r["result"]["resourceTemplates"][0]["uriTemplate"],
        "fnchain://api/{api_id}"
    );
}

#[test]
fn skill_digests_and_sizes_match_the_bytes() {
    let d = data();
    let list = rpc(&d, "skills/list", json!({}));
    let skills_arr = list["result"]["skills"].as_array().unwrap();
    assert_eq!(skills_arr.len(), 1);
    assert!(list["result"].get("nextCursor").is_none());
    let s = &skills_arr[0];
    assert_eq!(s["uri"], "skill://fnchain/SKILL.md");
    assert_eq!(s["frontmatter"]["name"], "fnchain");
    assert!(s["frontmatter"]["description"].as_str().unwrap().len() > 20);
    let files = s["resources"].as_array().unwrap();
    assert!(files.iter().any(|f| f["uri"] == s["uri"]));
    for f in files {
        let uri = f["uri"].as_str().unwrap();
        assert!(uri.starts_with("skill://fnchain/"));
        let read = rpc(&d, "resources/read", json!({ "uri": uri }));
        let bytes = read["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .as_bytes();
        assert_eq!(f["size"], bytes.len());
        let want = format!("sha256:{}", hex::encode(Sha256::digest(bytes)));
        assert_eq!(f["digest"], want);
        let hexpart = want.strip_prefix("sha256:").unwrap();
        assert!(
            hexpart.len() == 64
                && hexpart
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }
    let get = rpc(
        &d,
        "skills/get",
        json!({ "uri": "skill://fnchain/SKILL.md" }),
    );
    assert_eq!(get["result"]["skill"], *s);
    let miss = rpc(&d, "skills/get", json!({ "uri": "skill://other/SKILL.md" }));
    assert_eq!(miss["error"]["code"], -32602);
    assert_eq!(miss["error"]["data"]["error"]["code"], "agents.unknown_uri");
    let bad = rpc(&d, "skills/list", json!({ "cursor": 1 }));
    assert_eq!(bad["error"]["code"], -32602);
}

#[test]
fn skill_frontmatter_matches_the_file_verbatim() {
    let text = skills::FILES[0].1;
    let fm = skills::frontmatter();
    let head = text.split("\n---\n").next().unwrap();
    let obj = fm.as_object().unwrap();
    assert_eq!(obj.len(), head.lines().skip(1).count());
    for (k, v) in obj {
        let line = format!("{k}: {}", v.as_str().unwrap());
        assert!(head.lines().any(|l| l == line), "{line}");
        // A plain YAML scalar must not hold `: ` or start with a quote.
        assert!(!v.as_str().unwrap().contains(": "));
    }
    assert_eq!(fm["name"], skills::NAME);
}

#[test]
fn tool_help_pages_are_complete() {
    for t in tools::definitions().as_array().unwrap() {
        assert!(t["title"].is_string());
        assert!(t["description"].as_str().unwrap().len() > 40);
        assert_eq!(t["inputSchema"]["type"], "object");
        for (name, prop) in t["inputSchema"]["properties"].as_object().unwrap() {
            assert!(prop["description"].is_string(), "{}.{name}", t["name"]);
            assert!(prop.get("type").is_some(), "{}.{name}", t["name"]);
        }
    }
}

#[test]
fn every_tool_result_carries_structured_content() {
    let d = data();
    for (tool, args) in [
        (tools::LIST_RESOURCES, json!({})),
        (tools::LIST_ACTIONS, json!({ "resource": "evm.tx" })),
        (
            tools::GET_SCHEMA,
            json!({ "resource": "evm.tx", "action": "decode" }),
        ),
        (tools::LIST_ACTIONS, json!({ "resource": "nope" })),
    ] {
        let r = rpc(&d, "tools/call", json!({ "name": tool, "arguments": args }));
        let res = &r["result"];
        assert!(res["structuredContent"].is_object(), "{tool}");
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(!text.is_empty());
    }
    let plan = match dispatch(
        &d,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tools::INVOKE,
            "arguments": { "resource": "evm.tx", "action": "decode", "payload": { "tx": "0x01" } } } }),
    ) {
        Step::Invoke { plan, .. } => plan,
        other => panic!("{other:?}"),
    };
    let reply = GatewayReply {
        status: 200,
        body: json!({ "summary": "ok", "to": "0xab" }),
        ..Default::default()
    };
    let res = tools::invoke_result(&plan, &reply);
    assert_eq!(res["structuredContent"]["to"], "0xab");
}
