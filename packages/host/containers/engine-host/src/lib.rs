//! `fnchain-engine-host`: the domain engines on the VPS (ADR-045).
//!
//! While the account is on the Workers Free plan (about 10 ms of CPU per invocation, MEM-045),
//! the APIs and jobs that need more run here. A Worker forwards the call, signed with the
//! internal HMAC, and gets the answer a Worker would have given.
//!
//! - `POST /internal/call`: the contract of a Worker's `/internal/call` ([`call`]).
//! - `POST /internal/jobs/run`: runs a job's compute step and streams the result file back
//!   ([`jobs`], wire format in `fnchain_shared_core::enginewire`). The jobs Worker keeps D1, R2,
//!   credits and raw events; the host holds none of their credentials.
//! - `GET /health`.

pub mod bench;
pub mod call;
pub mod jobs;
pub mod limits;
pub mod native;
pub mod pool;
pub mod replay;
pub mod server;
pub mod stress;

use fnchain_shared_core::hostsig::{self, Incoming};
use fnchain_shared_core::{ApiError, codes, internal};
use fnchain_shared_engine::Engine;
use serde_json::{Value, json};
use std::io::{Cursor, Read};

/// Every domain engine this host serves. A new domain is one more line.
pub fn engines() -> Vec<Engine> {
    vec![
        fnchain_evm_core::engine(),
        fnchain_util_core::engine(),
        fnchain_solana_core::engine(),
    ]
}

/// One log line: JSON with `domain`, like every other part of the platform.
pub fn log(event: &str, fields: Value) {
    let mut line = json!({ "domain": "host", "event": event, "ts": native::now_ms(), "version": fnchain_shared_core::VERSION });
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
    /// `INTERNAL_ACCEPT_V1=1` also accepts the old signature, which does not cover the headers
    /// and has no nonce: only for the minutes of a rolling deploy (ADR-047). Off by default.
    pub accept_v1: bool,
    pub limits: limits::Limits,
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
            accept_v1: var("INTERNAL_ACCEPT_V1").as_deref() == Some("1"),
            limits: limits::Limits::default(),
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
    pub fn has_fresh_header(&self, cfg: &Config) -> bool {
        let now = native::now_ms();
        self.header(internal::HEADER).is_some_and(|h| {
            hostsig::fresh(&h, now)
                || (cfg.accept_v1
                    && h.split_once('.')
                        .and_then(|(ts, _)| ts.parse::<i64>().ok())
                        .is_some_and(|ts| (now - ts).abs() <= internal::MAX_SKEW_MS))
        })
    }

    /// Check the signature against `signed_body` (ADR-047): the v2 signature over the method,
    /// path, body and every header the host reads, and a nonce not seen before. Any failure is
    /// `internal_only`, logged with its reason.
    pub fn check_signature(&self, cfg: &Config, signed_body: &[u8]) -> Result<(), ApiError> {
        let now = native::now_ms();
        let refuse = |reason: String| {
            log(
                "signature_refused",
                json!({ "path": self.path, "reason": reason }),
            );
            ApiError::of(&codes::INTERNAL_ONLY)
        };
        let req = Incoming {
            method: &self.method,
            path: &self.path,
            query: &self.query,
            headers: &self.headers,
        };
        match hostsig::verify(&cfg.secret, now, &req, signed_body) {
            Ok(parts) => {
                match replay::shared().record(parts.nonce, parts.ts, now, replay::MAX_NONCES) {
                    replay::Seen::First => Ok(()),
                    replay::Seen::Again => Err(refuse("replayed".into())),
                    replay::Seen::Full => Err(refuse("nonce_set_full".into())),
                }
            }
            Err(hostsig::Refused::Malformed)
                if cfg.accept_v1 && self.signed_v1(cfg, signed_body) =>
            {
                log("legacy_signature", json!({ "path": self.path }));
                Ok(())
            }
            Err(e) => Err(refuse(e.reason())),
        }
    }

    /// The old signature (method, path, query, body; no headers, no nonce).
    fn signed_v1(&self, cfg: &Config, signed_body: &[u8]) -> bool {
        self.header(internal::HEADER).is_some_and(|sig| {
            internal::verify(
                &cfg.secret,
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
    fnchain_shared_core::ids::request_id(native::now_ms(), &r)
}
