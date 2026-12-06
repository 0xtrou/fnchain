use serde_json::Value;
use snapfzz_shared_engine::Ctx;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (id, cases, out) = (&args[1], &args[2], &args[3]);
    let engine = snapfzz_evm_core::engine();
    let api = engine.get(id, 1).expect("api");
    let list: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(cases).unwrap()).unwrap();
    let mut res = Vec::new();
    for mut c in list {
        let input = c["input"].clone();
        let got = futures::executor::block_on(api.call(input, Ctx::pure()));
        let name = c["name"].as_str().unwrap().to_string();
        if c.get("error").and_then(Value::as_str) == Some("?") {
            match &got {
                Ok(v) => {
                    println!("{name}: output {}", v.get("valid").unwrap_or(&Value::Null));
                    c.as_object_mut().unwrap().remove("error");
                }
                Err(e) => {
                    println!("{name}: error {}", e.code());
                    c["error"] = Value::String(e.code().to_string());
                }
            }
        }
        match (c.get("error").and_then(Value::as_str), got) {
            (Some(want), Err(e)) => assert_eq!(e.code(), want, "{name}"),
            (Some(want), Ok(v)) => panic!("{name}: wanted {want}, got {v}"),
            (None, Ok(v)) => {
                c["output"] = v;
            }
            (None, Err(e)) => panic!("{name}: {} {}", e.code(), e.message),
        }
        res.push(c);
    }
    std::fs::write(out, serde_json::to_string_pretty(&res).unwrap() + "\n").unwrap();
}
