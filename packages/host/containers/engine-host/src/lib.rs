//! `snapfzz-engine-host`: the domain engines on the VPS (ADR-045).
//!
//! While the account is on the Workers Free plan (about 10 ms of CPU per invocation, MEM-045),
//! the APIs and jobs that need more run here. A Worker forwards the call, signed with the
//! internal HMAC, and gets the answer a Worker would have given.
//!
//! - `POST /internal/call`: the contract of a Worker's `/internal/call` ([`call`]).
//! - `POST /internal/jobs/run`: runs a job's compute step and streams the result file back
//!   ([`jobs`], wire format in `snapfzz_shared_core::enginewire`). The jobs Worker keeps D1, R2,
//!   credits and raw events; the host holds none of their credentials.
//! - `GET /health`.

pub mod bench;
pub mod call;
pub mod jobs;
pub mod native;
pub mod server;
pub mod stress;

use serde_json::{Value, json};
use snapfzz_shared_core::internal;
use snapfzz_shared_engine::Engine;
use std::io::{Cursor, Read};

/// Every domain engine this host serves. A new domain is one more line.
pub fn engines() -> Vec<Engine> {
    vec![
        snapfzz_evm_core::engine(),
        snapfzz_util_core::engine(),
        snapfzz_solana_core::engine(),
    ]
}

/// One log line: JSON with `domain`, like every other part of the platform.
pub fn log(event: &str, fields: Value) {
    let mut line = json!({ "domain": "host", "event": event, "ts": native::now_ms(), "version": snapfzz_shared_core::VERSION });
    if let (Some(l), Value::Object(f)) = (line.as_object_mut(), fields) {
        l.extend(f);
    }
    println!("{line}");
}

/// Settings from the environment.
#[derive(Debug, Clone)]
pub struct Config {
    pub listen: String,
    /// `INTERNAL_SECRET`. Empty means every signed route is refused.
    pub secret: String,
    /// The toolchain container, for the APIs that compile (`TOOLCHAIN_ORIGIN`).
    pub toolchain_origin: String,
    /// Requests handled at once (`HOST_THREADS`).
    pub threads: usize,
}

impl Config {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        Config {
            listen: var("LISTEN").unwrap_or_else(|| "0.0.0.0:8080".into()),
            secret: var("INTERNAL_SECRET").unwrap_or_default(),
            toolchain_origin: var("TOOLCHAIN_ORIGIN")
                .unwrap_or_else(|| "http://toolchain:8080".into()),
            threads: var("HOST_THREADS")
                .and_then(|n| n.parse().ok())
                .unwrap_or(4)
                .max(1),
        }
    }
}

/// A request as the handlers see it. `body` is empty for a job run, which reads its own stream.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    }

    /// Whether the request carries an internal signature header with a fresh timestamp. This is
    /// not the signature check (the signature covers the body, which is read after this): it only
    /// lets the host refuse a request with no usable header before it spends a thread reading
    /// a body for it.
    pub fn has_fresh_header(&self) -> bool {
        self.header(internal::HEADER)
            .and_then(|h| h.split_once('.').and_then(|(ts, _)| ts.parse::<i64>().ok()))
            .is_some_and(|ts| (native::now_ms() - ts).abs() <= internal::MAX_SKEW_MS)
    }

    /// Whether `signed_body` carries a valid internal signature for this request.
    pub fn signed(&self, secret: &str, signed_body: &[u8]) -> bool {
        self.header(internal::HEADER).is_some_and(|sig| {
            internal::verify(
                secret,
                native::now_ms(),
                &self.method,
                &self.path,
                &self.query,
                signed_body,
                &sig,
            )
        })
    }
}

pub enum Body {
    Bytes(Vec<u8>),
    /// Sent chunked, as the reader produces it.
    Stream(Box<dyn Read + Send>),
}

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

impl Reply {
    pub fn json(status: u16, headers: Vec<(String, String)>, body: &Value) -> Reply {
        Reply {
            status,
            headers,
            body: Body::Bytes(body.to_string().into_bytes()),
        }
    }

    /// The body as bytes, for tests and non-streaming callers.
    pub fn into_bytes(self) -> Vec<u8> {
        match self.body {
            Body::Bytes(b) => b,
            Body::Stream(mut r) => {
                let mut out = Vec::new();
                let _ = r.read_to_end(&mut out);
                out
            }
        }
    }
}

impl Body {
    pub(crate) fn into_reader(self) -> (Box<dyn Read + Send>, Option<usize>) {
        match self {
            Body::Bytes(b) => {
                let n = b.len();
                (Box::new(Cursor::new(b)), Some(n))
            }
            Body::Stream(r) => (r, None),
        }
    }
}

/// A request id from the caller (`req_…`) or a new one.
pub fn request_id(req: &Request) -> String {
    if let Some(id) = req.header("X-Request-Id")
        && id.starts_with("req_")
        && id.len() <= 64
    {
        return id;
    }
    let mut r = [0u8; 10];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut r);
    }
    snapfzz_shared_core::ids::request_id(native::now_ms(), &r)
}
