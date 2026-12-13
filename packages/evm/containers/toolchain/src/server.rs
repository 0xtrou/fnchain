//! The HTTP side: `GET /health` and `POST /compile`. The server listens on the
//! VPS loopback behind Caddy. `/compile` needs the `X-Fnchain-Internal`
//! signature the evm Worker adds (HMAC with `INTERNAL_SECRET`); anything else is
//! refused with 401.

use crate::compilers;
use crate::run::{MAX_INPUT, Outcome, compile};
use fnchain_shared_core::internal;
use serde_json::{Value, json};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server};

pub struct Config {
    pub dir: PathBuf,
    pub limit: Duration,
    /// Compiles that may run at once; more get `busy`.
    pub parallel: usize,
    /// `INTERNAL_SECRET`. Empty means every signed route is refused.
    pub secret: String,
}

impl Config {
    /// `COMPILERS_DIR`, `COMPILE_TIMEOUT_MS` and `COMPILE_PARALLEL`, with defaults for the image.
    pub fn from_env() -> Self {
        let num = |name: &str, default: u64| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        Config {
            dir: std::env::var("COMPILERS_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("/opt/compilers")),
            limit: Duration::from_millis(num("COMPILE_TIMEOUT_MS", 20_000)),
            parallel: num("COMPILE_PARALLEL", 2) as usize,
            secret: std::env::var("INTERNAL_SECRET").unwrap_or_default(),
        }
    }
}

fn reply(req: Request, status: u16, body: &Value) {
    let json = Header::from_bytes("content-type", "application/json").expect("static header");
    let _ = req.respond(
        Response::from_string(body.to_string())
            .with_status_code(status)
            .with_header(json),
    );
}

/// What `handle` needs to know about a request besides its body.
pub struct Call<'a> {
    pub method: &'a Method,
    pub path: &'a str,
    pub query: &'a str,
    pub signature: Option<&'a str>,
    pub now_ms: i64,
}

/// Answer one request. Public so tests can drive it without a socket.
pub fn handle(cfg: &Config, busy: &AtomicUsize, call: &Call<'_>, body: &[u8]) -> (u16, Value) {
    let (method, path) = (call.method, call.path);
    if (method, path) == (&Method::Get, "/health") {
        return (200, json!({ "ok": true }));
    }
    let signed = call.signature.is_some_and(|sig| {
        internal::verify(
            &cfg.secret,
            call.now_ms,
            method.as_str(),
            path,
            call.query,
            body,
            sig,
        )
    });
    if !signed {
        return (
            401,
            json!({ "status": "unauthorized", "message": "missing or invalid internal signature" }),
        );
    }
    match (method, path) {
        (Method::Get, "/compilers") => {
            let list: Vec<Value> = compilers()
                .unwrap_or_default()
                .iter()
                .map(|c| json!({ "language": c.language, "version": c.version }))
                .collect();
            (200, json!({ "ok": true, "compilers": list }))
        }
        (Method::Post, "/compile") => {
            let Ok(req) = serde_json::from_slice::<Value>(body) else {
                return (
                    400,
                    json!({ "status": "bad_request", "message": "body is not JSON" }),
                );
            };
            let field = |k: &str| req.get(k).and_then(Value::as_str).map(str::to_owned);
            let (Some(language), Some(version), Some(standard_json)) = (
                field("language"),
                field("version"),
                req.get("standard_json"),
            ) else {
                return (
                    400,
                    json!({ "status": "bad_request", "message": "language, version and standard_json are required" }),
                );
            };
            if busy.fetch_add(1, Ordering::SeqCst) >= cfg.parallel {
                busy.fetch_sub(1, Ordering::SeqCst);
                return (200, json!({ "status": "busy" }));
            }
            let outcome = compile(&cfg.dir, &language, &version, standard_json, cfg.limit);
            busy.fetch_sub(1, Ordering::SeqCst);
            let ok = !matches!(outcome, Outcome::BadRequest(_));
            (if ok { 200 } else { 400 }, outcome.to_json(cfg.limit))
        }
        _ => (404, json!({ "status": "not_found" })),
    }
}

/// Listen on `addr` until the process is stopped.
pub fn serve(addr: &str, cfg: Config) -> Result<(), String> {
    let server = Server::http(addr).map_err(|e| format!("listen on {addr}: {e}"))?;
    let cfg = Arc::new(cfg);
    let busy = Arc::new(AtomicUsize::new(0));
    for mut req in server.incoming_requests() {
        let (cfg, busy) = (cfg.clone(), busy.clone());
        std::thread::spawn(move || {
            let mut body = Vec::new();
            let read = req
                .as_reader()
                .take(MAX_INPUT as u64 + 1)
                .read_to_end(&mut body);
            if read.is_err() || body.len() > MAX_INPUT {
                return reply(
                    req,
                    413,
                    &json!({ "status": "bad_request", "message": "body too large" }),
                );
            }
            let method = req.method().clone();
            let url = req.url().to_string();
            let (path, query) = internal::split_query(&url);
            let signature = req
                .headers()
                .iter()
                .find(|h| h.field.equiv(internal::HEADER))
                .map(|h| h.value.as_str().to_string());
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let call = Call {
                method: &method,
                path,
                query,
                signature: signature.as_deref(),
                now_ms,
            };
            let (status, out) = handle(&cfg, &busy, &call, &body);
            reply(req, status, &out);
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret";

    fn cfg() -> Config {
        Config {
            dir: PathBuf::from("/nonexistent"),
            limit: Duration::from_secs(1),
            parallel: 1,
            secret: SECRET.into(),
        }
    }

    /// Run a request signed the way the Worker signs it.
    fn run(busy: &AtomicUsize, method: Method, path: &str, body: &[u8]) -> (u16, Value) {
        let sig = internal::sign(SECRET, 1_000, method.as_str(), path, "", body);
        let call = Call {
            method: &method,
            path,
            query: "",
            signature: Some(&sig),
            now_ms: 1_000,
        };
        handle(&cfg(), busy, &call, body)
    }

    #[test]
    fn unsigned_and_wrongly_signed_calls_are_refused() {
        let busy = AtomicUsize::new(0);
        let body = br#"{"language":"solidity","version":"0.8.28","standard_json":{}}"#;
        let none = Call {
            method: &Method::Post,
            path: "/compile",
            query: "",
            signature: None,
            now_ms: 1_000,
        };
        assert_eq!(handle(&cfg(), &busy, &none, body).0, 401);
        let bad = internal::sign("other", 1_000, "POST", "/compile", "", body);
        let call = Call {
            signature: Some(&bad),
            ..none
        };
        assert_eq!(handle(&cfg(), &busy, &call, body).0, 401);
        let sig = internal::sign(SECRET, 1_000, "POST", "/compile", "", b"{}");
        let call = Call {
            signature: Some(&sig),
            ..none
        };
        assert_eq!(handle(&cfg(), &busy, &call, body).0, 401, "body is covered");
        let stale = Call {
            now_ms: 500_000,
            signature: Some(&sig),
            ..none
        };
        assert_eq!(
            handle(&cfg(), &busy, &stale, b"{}").0,
            401,
            "old signatures expire"
        );
        let unset = Config {
            secret: String::new(),
            ..cfg()
        };
        let sig = internal::sign("", 1_000, "POST", "/compile", "", body);
        let call = Call {
            signature: Some(&sig),
            ..none
        };
        assert_eq!(
            handle(&unset, &busy, &call, body).0,
            401,
            "no secret, no access"
        );
    }

    #[test]
    fn health_is_open_and_lists_nothing() {
        let call = Call {
            method: &Method::Get,
            path: "/health",
            query: "",
            signature: None,
            now_ms: 0,
        };
        let (status, v) = handle(&cfg(), &AtomicUsize::new(0), &call, b"");
        assert_eq!((status, v), (200, json!({ "ok": true })));
    }

    #[test]
    fn signed_compilers_lists_the_pinned_set() {
        let (status, v) = run(&AtomicUsize::new(0), Method::Get, "/compilers", b"");
        assert_eq!(status, 200);
        assert!(v["compilers"].as_array().unwrap().len() >= 10);
    }

    #[test]
    fn bad_bodies_and_routes() {
        let busy = AtomicUsize::new(0);
        assert_eq!(run(&busy, Method::Post, "/compile", b"nope").0, 400);
        assert_eq!(run(&busy, Method::Post, "/compile", b"{}").0, 400);
        assert_eq!(run(&busy, Method::Get, "/other", b"").0, 404);
        let body = br#"{"language":"solidity","version":"0.0.1","standard_json":{}}"#;
        let (status, v) = run(&busy, Method::Post, "/compile", body);
        assert_eq!(
            (status, v["status"].as_str()),
            (200, Some("unknown_compiler"))
        );
    }

    #[test]
    fn extra_compiles_get_busy() {
        let busy = AtomicUsize::new(1);
        let body = br#"{"language":"solidity","version":"0.8.28","standard_json":{}}"#;
        let (status, v) = run(&busy, Method::Post, "/compile", body);
        assert_eq!((status, v["status"].as_str()), (200, Some("busy")));
        assert_eq!(busy.load(Ordering::SeqCst), 1);
    }
}
