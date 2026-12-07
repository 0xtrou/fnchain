//! The HTTP side. The host listens on the VPS loopback behind Caddy; every route except
//! `GET /health` needs the `X-Snapfzz-Internal` signature a Worker adds.
//!
//! A fixed set of threads takes requests, so the node health memory of each thread (ADR-042)
//! lives as long as the process, and a flood cannot start more work than `HOST_THREADS`.

use crate::call::{self, error_reply};
use crate::{Config, Reply, Request, jobs, request_id};
use serde_json::json;
use snapfzz_shared_core::enginewire::{CALL_PATH, JOB_RUN_PATH, JOB_VALIDATE_PATH};
use snapfzz_shared_core::internal::split_query;
use snapfzz_shared_core::{ApiError, codes};
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Response, Server, StatusCode};

/// Largest body of `/internal/call`, as on the Workers (`MAX_BODY`).
const MAX_BODY: usize = 1024 * 1024;

/// Route one request. `body` is the raw request stream.
pub fn route(cfg: &Config, req: Request, body: &mut dyn Read) -> Reply {
    let rid = request_id(&req);
    // Every route but `/health` is signed. A request without a usable header is refused before
    // its body is read, so an unauthenticated client cannot hold a thread with a slow upload.
    let signed_route = matches!(
        (req.method.as_str(), req.path.as_str()),
        ("POST", CALL_PATH | JOB_RUN_PATH | JOB_VALIDATE_PATH)
    );
    if signed_route && !req.has_fresh_header() {
        return error_reply(&ApiError::of(&codes::INTERNAL_ONLY), &rid);
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/health") => {
            let apis: Vec<String> = crate::engines()
                .iter()
                .flat_map(|e| e.apis().map(|a| a.tag()).collect::<Vec<_>>())
                .collect();
            let body = json!({ "ok": true, "domain": "host", "version": snapfzz_shared_core::VERSION, "apis": apis });
            Reply::json(200, call::json_headers(&rid), &body)
        }
        ("POST", CALL_PATH) => {
            let mut bytes = Vec::new();
            let read = body.take(MAX_BODY as u64 + 1).read_to_end(&mut bytes);
            if read.is_err() || bytes.len() > MAX_BODY {
                return error_reply(&ApiError::of(&codes::BODY_TOO_LARGE), &rid);
            }
            call::handle(cfg, &Request { body: bytes, ..req }, &rid)
        }
        ("POST", JOB_RUN_PATH) => jobs::handle(cfg, &req, body, &rid),
        ("POST", JOB_VALIDATE_PATH) => {
            let mut bytes = Vec::new();
            let read = body.take(MAX_BODY as u64 * 2 + 1).read_to_end(&mut bytes);
            if read.is_err() || bytes.len() > MAX_BODY * 2 {
                return error_reply(&ApiError::of(&codes::BODY_TOO_LARGE), &rid);
            }
            call::validate(cfg, &Request { body: bytes, ..req }, &rid)
        }
        _ => error_reply(&ApiError::of(&codes::ROUTE_NOT_FOUND), &rid),
    }
}

fn respond(req: tiny_http::Request, reply: Reply) {
    let headers: Vec<Header> = reply
        .headers
        .iter()
        .filter_map(|(k, v)| Header::from_bytes(k.as_bytes(), v.as_bytes()).ok())
        .collect();
    let (reader, len) = reply.body.into_reader();
    let _ = req.respond(Response::new(
        StatusCode(reply.status),
        headers,
        reader,
        len,
        None,
    ));
}

fn serve_one(cfg: &Config, mut req: tiny_http::Request) {
    let url = req.url().to_string();
    let (path, query) = split_query(&url);
    let meta = Request {
        method: req.method().as_str().to_ascii_uppercase(),
        path: path.to_string(),
        query: query.to_string(),
        headers: req
            .headers()
            .iter()
            .map(|h| (h.field.to_string(), h.value.to_string()))
            .collect(),
        body: Vec::new(),
    };
    // A panic in one request answers 500 and leaves the thread, and the process, running.
    let reader = req.as_reader();
    let rid = request_id(&meta);
    let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| route(cfg, meta, reader)))
        .unwrap_or_else(|_| error_reply(&ApiError::internal("the host panicked"), &rid));
    respond(req, reply);
}

/// Listen on `cfg.listen` until the process is stopped.
pub fn serve(cfg: Config) -> Result<(), String> {
    let server =
        Arc::new(Server::http(&cfg.listen).map_err(|e| format!("listen on {}: {e}", cfg.listen))?);
    crate::log(
        "listening",
        json!({ "addr": cfg.listen, "threads": cfg.threads }),
    );
    let cfg = Arc::new(cfg);
    let workers: Vec<_> = (0..cfg.threads)
        .map(|_| {
            let (server, cfg) = (server.clone(), cfg.clone());
            std::thread::spawn(move || {
                while let Ok(req) = server.recv() {
                    serve_one(&cfg, req);
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
    Ok(())
}

/// Bind an ephemeral loopback port and serve in the background; for tests. Returns the base URL.
pub fn serve_for_tests(cfg: Config) -> Result<String, String> {
    let server = Arc::new(Server::http("127.0.0.1:0").map_err(|e| e.to_string())?);
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .ok_or("no port")?;
    let cfg = Arc::new(cfg);
    for _ in 0..cfg.threads {
        let (server, cfg) = (server.clone(), cfg.clone());
        std::thread::spawn(move || {
            while let Ok(req) = server.recv() {
                serve_one(&cfg, req);
            }
        });
    }
    Ok(format!("http://127.0.0.1:{port}"))
}
