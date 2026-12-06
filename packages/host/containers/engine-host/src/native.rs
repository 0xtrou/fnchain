//! What a handler may reach from the host: nodes and tools, without the Worker runtime.
//!
//! - Nodes follow the resolver of ADR-042, the same code a Worker runs: the secret
//!   `RPC_<NETWORK>` first (read from the environment), then the public directory filtered by
//!   measured capability, with failover. Only the transport differs: a blocking HTTP client.
//! - Tools (the compilers) are the toolchain container, reached over the Docker network.

use futures::future::LocalBoxFuture;
use serde_json::Value;
use snapfzz_shared_core::networks::port_var;
use snapfzz_shared_core::{ApiError, internal};
use snapfzz_shared_edge::rpc::{Directory, Health, Resolver, TIMEOUT_MS, Transport};
use snapfzz_shared_engine::{Rpc, Tools};
use std::cell::RefCell;
use std::io::Read;
use std::rc::Rc;
use std::time::Duration;

/// Wall clock in milliseconds.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// A response body is read up to this many bytes.
const MAX_RESPONSE: u64 = 64 * 1024 * 1024;

/// POST JSON, return the status and the text. A status of 4xx or 5xx is an answer, not an error.
fn post(
    url: &str,
    headers: &[(&str, String)],
    body: String,
    timeout: Duration,
) -> Result<(u16, String), String> {
    let agent = ureq::AgentBuilder::new().timeout(timeout).build();
    let mut req = agent.post(url).set("content-type", "application/json");
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let res = match req.send_string(&body) {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(e) => return Err(e.to_string()),
    };
    let status = res.status();
    let mut text = String::new();
    res.into_reader()
        .take(MAX_RESPONSE)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok((status, text))
}

/// The resolver's transport: one blocking request with the resolver's time limit.
pub struct UreqTransport;

impl Transport for UreqTransport {
    fn post(
        &self,
        url: String,
        body: String,
    ) -> LocalBoxFuture<'static, Result<(u16, String), ApiError>> {
        let out = post(&url, &[], body, Duration::from_millis(TIMEOUT_MS))
            .map_err(|_| ApiError::upstream("the node did not answer"));
        Box::pin(async move { out })
    }
}

thread_local! {
    static HEALTH: Rc<RefCell<Health>> = Rc::new(RefCell::new(Health::default()));
}

/// Node access on the host: the resolver of ADR-042 with the secrets from the environment.
pub struct NativeRpc;

impl Rpc for NativeRpc {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let Some(var) = port_var(&network) else {
            return Box::pin(async {
                Err(ApiError::invalid(
                    "network",
                    "This network is not supported.",
                ))
            });
        };
        let secret = std::env::var(var).ok().filter(|s| !s.is_empty());
        let resolver = Resolver::new(
            Directory::embedded(),
            Rc::new(UreqTransport),
            HEALTH.with(Rc::clone),
            Rc::new(now_ms),
        );
        resolver.call(network, method, params, secret)
    }
}

/// `toolchain.compile` becomes `/compile`: the part after the first dot.
fn tool_path(tool: &str) -> Option<String> {
    let (name, op) = tool.split_once('.')?;
    let ok = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    (ok(name) && ok(op)).then(|| format!("/{op}"))
}

/// The toolchain container (compilers), signed with the internal secret.
pub struct HostTools {
    pub origin: String,
    pub secret: String,
}

impl Tools for HostTools {
    fn call(&self, tool: String, input: Value) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let (origin, secret) = (self.origin.clone(), self.secret.clone());
        let out = (|| {
            let path = tool_path(&tool)
                .ok_or_else(|| ApiError::internal(format!("bad tool name {tool}")))?;
            let body = input.to_string();
            let sig = internal::sign(&secret, now_ms(), "POST", &path, "", body.as_bytes());
            let url = format!("{}{path}", origin.trim_end_matches('/'));
            let (status, text) = post(
                &url,
                &[(internal::HEADER, sig)],
                body,
                Duration::from_secs(30),
            )
            .map_err(|e| ApiError::upstream(format!("{tool}: {e}")))?;
            let v: Value = serde_json::from_str(&text)
                .map_err(|_| ApiError::upstream(format!("{tool} sent invalid JSON ({status})")))?;
            if (200..300).contains(&status) {
                Ok(v)
            } else {
                Err(ApiError::upstream(format!(
                    "{tool} answered {status}: {}",
                    v["message"].as_str().unwrap_or("")
                )))
            }
        })();
        Box::pin(async move { out })
    }
}

#[cfg(test)]
mod tests {
    use super::tool_path;

    #[test]
    fn tool_names_map_to_routes() {
        assert_eq!(tool_path("toolchain.compile").as_deref(), Some("/compile"));
        assert_eq!(tool_path("toolchain.../x"), None);
        assert_eq!(tool_path("compile"), None);
    }
}
