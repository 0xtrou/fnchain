//! The RPC resolver (DEC-064, ADR-042): which node answers a call.
//!
//! For a network the order is: the Worker secret (`RPC_EVM_1`) when set, then the public endpoints from
//! `packages/catalog/rpc` that support what the method needs, in the listed order. A call fails over to the
//! next endpoint on a network error, a timeout, a non-2xx status (5xx and 429 above all) or a JSON-RPC
//! answer that says "not this node" (method not found, rate limited, missing trie node). An answer from a
//! node, including a JSON-RPC error such as `execution reverted`, is final.
//!
//! A short memory per isolate remembers an endpoint that just failed and tries it last for
//! [`DOWN_MS`]. A bundler (`bundler:evm:1`) never falls back to a public node: only its secret serves it.
//!
//! The directory is embedded at build time (`build.rs` compacts `packages/catalog/rpc/*.json`), so a missing
//! secret never breaks an API. An endpoint without measured flags serves nothing: run `bun run rpc:test`.

use futures::future::LocalBoxFuture;
use serde_json::{Value, json};
use snapfzz_shared_core::{ApiError, networks::BUNDLER_PREFIX};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

const EMBEDDED: &str = include_str!(concat!(env!("OUT_DIR"), "/rpc_directory.json"));

/// How long an endpoint that failed is tried last.
pub const DOWN_MS: i64 = 30_000;
/// Endpoints one call may try before it gives up (each is a subrequest).
pub const MAX_ATTEMPTS: usize = 3;
/// Time one endpoint gets to answer.
pub const TIMEOUT_MS: u64 = 5_000;

/// JSON-RPC error codes and message parts that mean "ask another node".
const FAILOVER_CODES: [i64; 2] = [-32601, -32005];
const FAILOVER_TEXT: [&str; 4] = [
    "rate limit",
    "limit exceeded",
    "too many requests",
    "missing trie node",
];

/// One public endpoint and the capabilities measured for it (`cap -> 1 or a number`).
#[derive(Debug, Clone, PartialEq)]
pub struct Endpoint {
    pub url: String,
    kind: String,
    caps: HashMap<String, u64>,
}

impl Endpoint {
    fn supports(&self, cap: &str, min: u64) -> bool {
        self.caps.get(cap).is_some_and(|n| *n >= min)
    }
}

/// The public directory: which method needs which capability, and the endpoints of each network.
#[derive(Debug, Default)]
pub struct Directory {
    methods: HashMap<String, HashMap<String, String>>,
    networks: HashMap<String, Vec<Endpoint>>,
}

impl Directory {
    /// Parse the compact form `build.rs` writes. Anything malformed is skipped.
    pub fn parse(text: &str) -> Directory {
        let doc: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let mut dir = Directory::default();
        for (kind, map) in doc["m"].as_object().into_iter().flatten() {
            let entries = map.as_object().into_iter().flatten();
            let entries = entries.filter_map(|(m, c)| Some((m.clone(), c.as_str()?.to_string())));
            dir.methods.insert(kind.clone(), entries.collect());
        }
        for (network, list) in doc["n"].as_object().into_iter().flatten() {
            let endpoints = list.as_array().into_iter().flatten().filter_map(|e| {
                let caps = e["s"].as_object()?;
                Some(Endpoint {
                    url: e["u"].as_str()?.to_string(),
                    kind: e["k"].as_str()?.to_string(),
                    caps: caps
                        .iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_u64()?)))
                        .collect(),
                })
            });
            dir.networks.insert(network.clone(), endpoints.collect());
        }
        dir
    }

    /// The directory built into this Worker.
    pub fn embedded() -> &'static Directory {
        static DIR: OnceLock<Directory> = OnceLock::new();
        DIR.get_or_init(|| Directory::parse(EMBEDDED))
    }

    /// Public endpoints of `network` that can answer `method`, in the listed order. Empty for a method
    /// the directory does not know: an unmeasured method is never sent to a public node.
    pub fn candidates(&self, network: &str, method: &str, params: &Value) -> Vec<&Endpoint> {
        let Some(list) = self.networks.get(network) else {
            return Vec::new();
        };
        list.iter()
            .filter(|e| {
                let Some(cap) = self.methods.get(&e.kind).and_then(|m| m.get(method)) else {
                    return false;
                };
                e.supports(cap, needed(method, params))
            })
            .collect()
    }

    /// The widest block range any listed endpoint of `network` serves for `eth_getLogs`.
    pub fn widest_logs(&self, network: &str) -> u64 {
        let list = self.networks.get(network).into_iter().flatten();
        list.filter_map(|e| e.caps.get("logsRange").copied())
            .max()
            .unwrap_or(0)
    }
}

/// What a call asks of an endpoint: 1 (the flag is on), or for `eth_getLogs` the block range.
fn needed(method: &str, params: &Value) -> u64 {
    if method != "eth_getLogs" {
        return 1;
    }
    let filter = &params[0];
    let block = |k: &str| {
        filter[k]
            .as_str()
            .and_then(|s| u64::from_str_radix(s.strip_prefix("0x")?, 16).ok())
    };
    match (block("fromBlock"), block("toBlock")) {
        (Some(from), Some(to)) if to >= from => to - from + 1,
        _ => 1,
    }
}

/// Sends one JSON-RPC request body to a URL. The Worker's transport has a time limit; tests script it.
pub trait Transport {
    fn post(
        &self,
        url: String,
        body: String,
    ) -> LocalBoxFuture<'static, Result<(u16, String), ApiError>>;
}

/// Endpoints that failed lately, by URL, with the time they may be tried in order again.
#[derive(Debug, Default)]
pub struct Health {
    down_until: HashMap<String, i64>,
}

impl Health {
    fn is_down(&self, url: &str, now: i64) -> bool {
        self.down_until.get(url).is_some_and(|until| *until > now)
    }
    fn mark_down(&mut self, url: &str, now: i64) {
        self.down_until.insert(url.to_string(), now + DOWN_MS);
    }
    fn mark_up(&mut self, url: &str) {
        self.down_until.remove(url);
    }
    /// Healthy endpoints first, then the ones that failed lately, each group in its given order.
    fn order(&self, urls: Vec<String>, now: i64) -> Vec<String> {
        let (down, up): (Vec<_>, Vec<_>) = urls.into_iter().partition(|u| self.is_down(u, now));
        up.into_iter().chain(down).collect()
    }
}

thread_local! {
    static HEALTH: Rc<RefCell<Health>> = Rc::new(RefCell::new(Health::default()));
}

/// What the answer of one endpoint means for the call.
#[derive(Debug, PartialEq)]
enum Verdict {
    Answer(Result<Value, String>),
    Next(String),
}

fn judge(status: u16, text: &str) -> Verdict {
    if !(200..300).contains(&status) {
        return Verdict::Next(format!("status {status}"));
    }
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Verdict::Next("invalid JSON".into());
    };
    match v.get("error").filter(|e| !e.is_null()) {
        None => Verdict::Answer(Ok(v.get("result").cloned().unwrap_or(Value::Null))),
        Some(e) => {
            let code = e["code"].as_i64().unwrap_or(0);
            let message = e["message"].as_str().unwrap_or("").to_ascii_lowercase();
            if FAILOVER_CODES.contains(&code) || FAILOVER_TEXT.iter().any(|t| message.contains(t)) {
                Verdict::Next(format!("node error {code}"))
            } else {
                Verdict::Answer(Err(e.to_string()))
            }
        }
    }
}

/// Picks the node for each call and fails over. Cheap to build per request.
pub struct Resolver {
    dir: &'static Directory,
    transport: Rc<dyn Transport>,
    health: Rc<RefCell<Health>>,
    clock: Rc<dyn Fn() -> i64>,
}

impl Resolver {
    pub fn new(
        dir: &'static Directory,
        transport: Rc<dyn Transport>,
        health: Rc<RefCell<Health>>,
        clock: Rc<dyn Fn() -> i64>,
    ) -> Self {
        Resolver {
            dir,
            transport,
            health,
            clock,
        }
    }

    /// The resolver a Worker uses: the embedded directory, `fetch` with a time limit, this isolate's health.
    pub fn edge() -> Self {
        Resolver::new(
            Directory::embedded(),
            Rc::new(EdgeTransport),
            HEALTH.with(Rc::clone),
            Rc::new(crate::now_ms),
        )
    }

    /// The URLs to try, in order: the secret, then the public endpoints, with endpoints that just failed last.
    pub fn plan(
        &self,
        network: &str,
        method: &str,
        params: &Value,
        secret: Option<&str>,
    ) -> Vec<String> {
        let mut urls: Vec<String> = secret.map(str::to_string).into_iter().collect();
        if !network.starts_with(BUNDLER_PREFIX) {
            let public = self.dir.candidates(network, method, params);
            urls.extend(public.into_iter().map(|e| e.url.clone()));
        }
        self.health.borrow().order(urls, (self.clock)())
    }

    /// Send `method` to the first node that answers. `secret` is the configured node URL, if any.
    pub fn call(
        &self,
        network: String,
        method: String,
        params: Value,
        secret: Option<String>,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let plan = self.plan(&network, &method, &params, secret.as_deref());
        let none = if method == "eth_getLogs" && secret.is_none() {
            format!(
                "no public node serves eth_getLogs over {} blocks on {network} (widest: {})",
                needed(&method, &params),
                self.dir.widest_logs(&network)
            )
        } else {
            format!("no node configured for {network}")
        };
        let body =
            json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
        let (transport, health, clock) = (
            self.transport.clone(),
            self.health.clone(),
            self.clock.clone(),
        );
        Box::pin(async move {
            if plan.is_empty() {
                return Err(ApiError::upstream(none));
            }
            let mut last = String::new();
            for url in plan.into_iter().take(MAX_ATTEMPTS) {
                let verdict = match transport.post(url.clone(), body.clone()).await {
                    Ok((status, text)) => judge(status, &text),
                    Err(_) => Verdict::Next("no answer".into()),
                };
                match verdict {
                    Verdict::Answer(r) => {
                        health.borrow_mut().mark_up(&url);
                        return r
                            .map_err(|e| ApiError::upstream(format!("{network} {method}: {e}")));
                    }
                    Verdict::Next(why) => {
                        health.borrow_mut().mark_down(&url, clock());
                        last = why;
                    }
                }
            }
            Err(ApiError::upstream(format!(
                "no node answered {method} on {network} ({last})"
            )))
        })
    }
}

/// `fetch` with a time limit: the Worker's transport.
pub struct EdgeTransport;

impl Transport for EdgeTransport {
    fn post(
        &self,
        url: String,
        body: String,
    ) -> LocalBoxFuture<'static, Result<(u16, String), ApiError>> {
        use futures::future::{Either, select};
        Box::pin(async move {
            let headers = [("content-type", "application/json".to_string())];
            let fetch = crate::https(worker::Method::Post, &url, &headers, Some(body));
            let timeout = worker::Delay::from(std::time::Duration::from_millis(TIMEOUT_MS));
            futures::pin_mut!(fetch, timeout);
            match select(fetch, timeout).await {
                Either::Left((r, _)) => r,
                Either::Right(_) => Err(ApiError::upstream("the node did not answer in time")),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use std::cell::Cell;
    use std::collections::VecDeque;

    type Answer = Result<(u16, String), ApiError>;

    /// Scripted answers per URL; a URL with nothing left answers as an unreachable host.
    #[derive(Default)]
    struct Mock {
        script: RefCell<HashMap<String, VecDeque<Answer>>>,
        log: RefCell<Vec<String>>,
    }

    impl Mock {
        fn say(&self, url: &str, answer: Result<(u16, String), ApiError>) {
            self.script
                .borrow_mut()
                .entry(url.into())
                .or_default()
                .push_back(answer);
        }
        fn ok(&self, url: &str, result: Value) {
            self.say(
                url,
                Ok((
                    200,
                    json!({ "jsonrpc": "2.0", "id": 1, "result": result }).to_string(),
                )),
            );
        }
        fn tried(&self) -> Vec<String> {
            self.log.borrow().clone()
        }
    }

    impl Transport for Rc<Mock> {
        fn post(
            &self,
            url: String,
            _: String,
        ) -> LocalBoxFuture<'static, Result<(u16, String), ApiError>> {
            self.log.borrow_mut().push(url.clone());
            let next = self
                .script
                .borrow_mut()
                .get_mut(&url)
                .and_then(VecDeque::pop_front);
            Box::pin(async move { next.unwrap_or_else(|| Err(ApiError::upstream("unreachable"))) })
        }
    }

    fn directory() -> &'static Directory {
        let text = json!({
            "m": { "evm": {
                "eth_call": "call", "eth_getProof": "getProof", "eth_getLogs": "logsRange",
                "eth_estimateUserOperationGas": "bundler"
            } },
            "n": { "evm:1": [
                { "k": "evm", "u": "https://a", "s": { "call": 1, "getProof": 1, "logsRange": 100 } },
                { "k": "evm", "u": "https://b", "s": { "call": 1, "logsRange": 1000 } },
                { "k": "evm", "u": "https://c", "s": { "call": 1, "getProof": 1, "logsRange": 10000 } },
                { "k": "evm", "u": "https://untested", "s": {} }
            ] }
        });
        Box::leak(Box::new(Directory::parse(&text.to_string())))
    }

    struct Rig {
        resolver: Resolver,
        mock: Rc<Mock>,
        time: Rc<Cell<i64>>,
    }

    fn rig() -> Rig {
        let mock = Rc::new(Mock::default());
        let time = Rc::new(Cell::new(1_000));
        let t = time.clone();
        let resolver = Resolver::new(
            directory(),
            Rc::new(mock.clone()),
            Rc::new(RefCell::new(Health::default())),
            Rc::new(move || t.get()),
        );
        Rig {
            resolver,
            mock,
            time,
        }
    }

    fn call(r: &Rig, method: &str, params: Value, secret: Option<&str>) -> Result<Value, ApiError> {
        block_on(r.resolver.call(
            "evm:1".into(),
            method.into(),
            params,
            secret.map(Into::into),
        ))
    }

    #[test]
    fn the_secret_goes_first_then_the_listed_order() {
        let r = rig();
        let plan = r
            .resolver
            .plan("evm:1", "eth_call", &json!([]), Some("https://secret"));
        assert_eq!(
            plan,
            ["https://secret", "https://a", "https://b", "https://c"]
        );
        let plan = r.resolver.plan("evm:1", "eth_call", &json!([]), None);
        assert_eq!(plan, ["https://a", "https://b", "https://c"]);
    }

    #[test]
    fn endpoints_are_filtered_by_capability() {
        let r = rig();
        let proof = r.resolver.plan("evm:1", "eth_getProof", &json!([]), None);
        assert_eq!(proof, ["https://a", "https://c"]);
        let logs = |range: u64| {
            let p = json!([{ "fromBlock": "0x64", "toBlock": format!("0x{:x}", 99 + range) }]);
            r.resolver.plan("evm:1", "eth_getLogs", &p, None)
        };
        assert_eq!(logs(100), ["https://a", "https://b", "https://c"]);
        assert_eq!(logs(101), ["https://b", "https://c"]);
        assert_eq!(logs(5000), ["https://c"]);
        assert!(logs(10_001).is_empty());
    }

    #[test]
    fn unknown_methods_networks_and_bundlers_get_no_public_node() {
        let r = rig();
        assert!(
            r.resolver
                .plan("evm:1", "eth_unheardOf", &json!([]), None)
                .is_empty()
        );
        assert!(
            r.resolver
                .plan("evm:10", "eth_call", &json!([]), None)
                .is_empty()
        );
        let bundler = r.resolver.plan(
            "bundler:evm:1",
            "eth_estimateUserOperationGas",
            &json!([]),
            None,
        );
        assert!(bundler.is_empty());
        let with = r.resolver.plan(
            "bundler:evm:1",
            "eth_estimateUserOperationGas",
            &json!([]),
            Some("https://b1"),
        );
        assert_eq!(with, ["https://b1"]);
    }

    #[test]
    fn nothing_to_try_is_an_upstream_error() {
        let r = rig();
        let e = block_on(
            r.resolver
                .call("evm:10".into(), "eth_call".into(), json!([]), None),
        )
        .unwrap_err();
        assert_eq!(e.code(), "upstream_unavailable");
        assert!(r.mock.tried().is_empty());
        let wide = json!([{ "fromBlock": "0x1", "toBlock": "0x100000" }]);
        let e = call(&r, "eth_getLogs", wide, None).unwrap_err();
        assert_eq!(e.code(), "upstream_unavailable");
    }

    #[test]
    fn a_failure_moves_on_to_the_next_endpoint() {
        let r = rig();
        r.mock.say("https://secret", Ok((500, "oops".into())));
        r.mock.say("https://a", Ok((429, "slow down".into())));
        r.mock.ok("https://b", json!("0x1"));
        let got = call(&r, "eth_call", json!([]), Some("https://secret")).unwrap();
        assert_eq!(got, json!("0x1"));
        assert_eq!(r.mock.tried(), ["https://secret", "https://a", "https://b"]);
    }

    #[test]
    fn timeouts_bad_json_and_not_this_node_errors_fail_over() {
        let r = rig();
        r.mock.say("https://a", Err(ApiError::upstream("timeout")));
        r.mock.say("https://b", Ok((200, "<html>".into())));
        let no_method = json!({ "error": { "code": -32601, "message": "method not found" } });
        r.mock.say("https://c", Ok((200, no_method.to_string())));
        let e = call(&r, "eth_call", json!([]), None).unwrap_err();
        assert_eq!(e.code(), "upstream_unavailable");
        assert_eq!(r.mock.tried(), ["https://a", "https://b", "https://c"]);
        let limited = json!({ "error": { "code": -32000, "message": "Rate limit exceeded" } });
        assert_eq!(
            judge(200, &limited.to_string()),
            Verdict::Next("node error -32000".into())
        );
    }

    #[test]
    fn a_node_answer_is_final_even_when_it_is_an_error() {
        let r = rig();
        let reverted = json!({ "error": { "code": 3, "message": "execution reverted" } });
        r.mock.say("https://a", Ok((200, reverted.to_string())));
        r.mock.ok("https://b", json!("0x1"));
        let e = call(&r, "eth_call", json!([]), None).unwrap_err();
        assert!(e.hides_detail());
        assert_eq!(r.mock.tried(), ["https://a"]);
    }

    #[test]
    fn a_null_error_field_is_not_an_error() {
        let ok = json!({ "result": "0x5", "error": null, "id": 1 });
        assert_eq!(
            judge(200, &ok.to_string()),
            Verdict::Answer(Ok(json!("0x5")))
        );
    }

    #[test]
    fn a_failed_endpoint_is_tried_last_until_the_pause_ends() {
        let r = rig();
        r.mock.say("https://a", Ok((503, String::new())));
        r.mock.ok("https://b", json!("0x1"));
        call(&r, "eth_call", json!([]), None).unwrap();
        let params = json!([]);
        assert_eq!(
            r.resolver.plan("evm:1", "eth_call", &params, None),
            ["https://b", "https://c", "https://a"]
        );
        r.time.set(1_000 + DOWN_MS);
        assert_eq!(
            r.resolver.plan("evm:1", "eth_call", &params, None),
            ["https://a", "https://b", "https://c"]
        );
    }

    #[test]
    fn an_answer_clears_the_mark() {
        let mut h = Health::default();
        h.mark_down("https://a", 0);
        assert!(h.is_down("https://a", 1));
        assert!(!h.is_down("https://a", DOWN_MS));
        h.mark_down("https://a", 0);
        h.mark_up("https://a");
        assert!(!h.is_down("https://a", 1));
    }

    #[test]
    fn a_call_tries_at_most_three_endpoints() {
        let r = rig();
        let e = call(&r, "eth_call", json!([]), Some("https://secret")).unwrap_err();
        assert_eq!(e.code(), "upstream_unavailable");
        assert_eq!(r.mock.tried().len(), MAX_ATTEMPTS);
    }

    #[test]
    fn the_embedded_directory_serves_the_main_networks() {
        let dir = Directory::embedded();
        for method in [
            "eth_call",
            "eth_getBlockByNumber",
            "eth_getCode",
            "eth_gasPrice",
        ] {
            assert!(
                !dir.candidates("evm:1", method, &json!([])).is_empty(),
                "{method}"
            );
        }
        assert!(
            !dir.candidates("solana:mainnet", "getAccountInfo", &json!([]))
                .is_empty()
        );
        assert!(
            dir.candidates("evm:1", "eth_call", &json!([]))
                .iter()
                .all(|e| e.url.starts_with("https://"))
        );
        let blocks = json!([{ "fromBlock": "0x1", "toBlock": "0x64" }]);
        assert!(!dir.candidates("evm:1", "eth_getLogs", &blocks).is_empty());
    }
}
