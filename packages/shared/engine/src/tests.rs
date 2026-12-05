use super::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct In {
    a: u64,
    b: u64,
}

#[derive(Serialize, JsonSchema)]
struct Out {
    sum: String,
}

fn add(i: In) -> Result<Out, ApiError> {
    let s =
        i.a.checked_add(i.b)
            .ok_or_else(|| ApiError::invalid("b", "Sum overflows."))?;
    Ok(Out { sum: s.to_string() })
}

const VECTORS: &str = r#"[
  { "name": "small", "input": { "a": 1, "b": 2 }, "output": { "sum": "3" } },
  { "name": "overflow", "input": { "a": 18446744073709551615, "b": 1 }, "error": "invalid_input" }
]"#;

fn add_v1() -> Api {
    Api::builder::<In, Out>("util.math.add", "1.2.0")
        .summary("Add two numbers")
        .vectors(VECTORS)
        .handler(add)
}

#[derive(Deserialize, JsonSchema)]
struct BlockIn {
    network: String,
}

#[derive(Serialize, JsonSchema)]
struct BlockOut {
    number: String,
}

async fn block(i: BlockIn, ctx: Ctx) -> Result<BlockOut, ApiError> {
    let v = ctx.rpc(&i.network, "eth_blockNumber", json!([])).await?;
    Ok(BlockOut {
        number: v.as_str().unwrap_or_default().to_string(),
    })
}

fn block_v2() -> Api {
    Api::builder::<BlockIn, BlockOut>("evm.block.latest", "2.0.1")
        .summary("Latest block number")
        .vectors(r#"[{ "name": "mainnet", "input": { "network": "evm:1" },
            "rpc": [{ "method": "eth_blockNumber", "result": "0x10" }], "output": { "number": "0x10" } }]"#)
        .handler_async(block)
}

fn run<T>(f: impl std::future::Future<Output = T>) -> T {
    futures::executor::block_on(f)
}

#[test]
fn dispatch_and_vectors() {
    let e = Engine::builder("util")
        .api(add_v1())
        .api(block_v2())
        .try_build()
        .map_err(|e| format!("{e:?}"))
        .unwrap();
    assert!(verify_vectors(&e).is_empty(), "{:?}", verify_vectors(&e));
    let (out, api) =
        run(e.dispatch("util.math.add", 1, json!({ "a": 2, "b": 3 }), Ctx::pure())).unwrap();
    assert_eq!(out, json!({ "sum": "5" }));
    assert_eq!(api.tag(), "util.math.add@1.2.0");
    let bad = run(e.dispatch("util.math.add", 1, json!({ "a": 2 }), Ctx::pure())).unwrap_err();
    assert_eq!(bad.code(), "invalid_input");
    let unknown = run(e.dispatch("util.math.add", 2, json!({}), Ctx::pure())).unwrap_err();
    assert_eq!(unknown.code(), "api_version_not_found");
    let missing = run(e.dispatch("util.math.mul", 1, json!({}), Ctx::pure())).unwrap_err();
    assert_eq!(missing.code(), "api_not_available");
    let pure = run(e.dispatch(
        "evm.block.latest",
        2,
        json!({ "network": "evm:1" }),
        Ctx::pure(),
    ))
    .unwrap_err();
    assert_eq!(pure.code(), "internal");
}

#[test]
fn spec_from_builder() {
    let s = add_v1().spec();
    assert_eq!(s.version, "1.2.0");
    assert_eq!(s.examples.len(), 1);
    assert_eq!(s.input_schema["required"], json!(["a", "b"]));
}

#[test]
fn vector_failures_are_reported() {
    let wrong = Api::builder::<In, Out>("util.math.add", "1.0.0")
        .summary("Add")
        .vectors(r#"[{ "name": "off", "input": { "a": 1, "b": 1 }, "output": { "sum": "3" } }]"#)
        .handler(add);
    let none = Api::builder::<In, Out>("util.math.sub", "1.0.0")
        .summary("Sub")
        .handler(add);
    let e = Engine::builder("util").api(wrong).api(none).build();
    let f = verify_vectors(&e);
    assert_eq!(f.len(), 2);
    assert!(f.iter().any(|x| x.reason == "no golden vectors"));
}

#[test]
fn build_rules() {
    let v = |ver| {
        Api::builder::<In, Out>("util.math.add", ver)
            .summary("Add")
            .handler(add)
    };
    let errs = Engine::builder("util")
        .api(v("1.0.0"))
        .api(v("1.1.0"))
        .api(v("0.1.0"))
        .api(v("2.0.0"))
        .api(v("3.0.0"))
        .api(v("4.0.0"))
        .api(Api::builder::<In, Out>("Util.add", "1.0.0").handler(add))
        .try_build()
        .err()
        .unwrap_or_default();
    assert!(errs.contains(&EngineError::Duplicate("util.math.add".into(), 1)));
    assert!(errs.contains(&EngineError::BadVersion(
        "util.math.add".into(),
        "0.1.0".into()
    )));
    assert!(errs.contains(&EngineError::TooManyMajors("util.math.add".into())));
    assert!(errs.contains(&EngineError::BadId("Util.add".into())));
    assert!(errs.contains(&EngineError::NoSummary("Util.add".into(), "1.0.0".into())));
}

#[test]
fn catalog_check() {
    let e = Engine::builder("util").api(add_v1()).build();
    let problems = e.check_catalog(Catalog::get());
    assert_eq!(
        problems,
        vec!["util.math.add: not in packages/catalog/apis.json"]
    );
}
