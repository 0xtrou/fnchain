//! The host signature (ADR-047) and limits (MEM-047 finding 4) over real HTTP: a stolen request
//! cannot be altered or sent again, the old signature only works while the rolling-deploy switch
//! is on, and slow or long requests end on time.

use fnchain_engine_host::limits::Limits;
use fnchain_engine_host::native::now_ms;
use fnchain_engine_host::{Config, server};
use fnchain_shared_core::enginewire::{
    Frame, FrameReader, JOB_RUN_PATH, RunHead, UploadRef, encode_head,
};
use fnchain_shared_core::{hostsig, internal};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const SECRET: &str = "signature-test-secret";
const CALL: &str = "/internal/call";

fn start(accept_v1: bool, limits: Limits) -> String {
    server::serve_for_tests(Config {
        listen: "127.0.0.1:0".into(),
        secret: SECRET.into(),
        toolchain_origin: "http://127.0.0.1:9".into(),
        threads: 2,
        accept_v1,
        limits,
    })
    .expect("start the host")
}

/// Default limits, v2 only: what production runs.
fn strict() -> &'static str {
    static B: OnceLock<String> = OnceLock::new();
    B.get_or_init(|| start(false, Limits::default()))
}

/// The rolling-deploy switch on.
fn legacy() -> &'static str {
    static B: OnceLock<String> = OnceLock::new();
    B.get_or_init(|| start(true, Limits::default()))
}

/// Short limits, to see them end requests.
fn hasty() -> &'static str {
    static B: OnceLock<String> = OnceLock::new();
    B.get_or_init(|| {
        start(
            false,
            Limits {
                call_body: Duration::from_secs(1),
                job_body: Duration::from_secs(1),
                call_timeout: Duration::ZERO,
                job_timeout: Duration::from_millis(1),
            },
        )
    })
}

fn nonce() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "{:016x}{:016x}",
        now_ms() as u64,
        N.fetch_add(1, Ordering::Relaxed) + (1 << 40)
    )
}

fn sign(path: &str, headers: &[(&str, String)], body: &[u8]) -> String {
    let h: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    hostsig::sign(SECRET, now_ms(), &nonce(), "POST", path, "", &h, body)
}

fn post(base: &str, path: &str, headers: &[(&str, String)], body: &[u8]) -> (u16, Vec<u8>) {
    let mut req = ureq::post(&format!("{base}{path}"));
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let res = match req.send_bytes(body) {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(e) => panic!("{path}: {e}"),
    };
    let status = res.status();
    let mut out = Vec::new();
    res.into_reader().read_to_end(&mut out).expect("read");
    (status, out)
}

fn code(body: &[u8]) -> String {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    v["error"]["code"].as_str().unwrap_or("").to_string()
}

/// A pure API on the host (`"host": "vps"`): `multi.chart.render` with its first golden input.
fn api() -> (Vec<(&'static str, String)>, Vec<u8>) {
    let engine = fnchain_util_core::engine();
    let a = engine
        .apis()
        .find(|a| a.tag().starts_with("multi.chart.render@"))
        .expect("multi.chart.render");
    let input = a
        .examples()
        .into_iter()
        .find_map(|v| v.get("output").and(v.get("input").cloned()))
        .expect("a golden vector");
    let headers = vec![
        ("X-Fnchain-Api-Id", "multi.chart.render".to_string()),
        ("X-Fnchain-Api-Version", "1".to_string()),
        ("X-Request-Id", "req_signature_test".to_string()),
    ];
    (headers, input.to_string().into_bytes())
}

type Headers = Vec<(&'static str, String)>;
type Tamper = fn(&mut Headers);

fn signed_call() -> (Headers, Vec<u8>) {
    let (mut h, body) = api();
    let sig = sign(CALL, &h, &body);
    h.push((internal::HEADER, sig));
    (h, body)
}

#[test]
fn a_signed_call_works_once() {
    let (h, body) = signed_call();
    let (status, out) = post(strict(), CALL, &h, &body);
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&out));
    let (status, out) = post(strict(), CALL, &h, &body);
    assert_eq!((status, code(&out)), (403, "internal_only".into()));
}

#[test]
fn a_tampered_header_is_refused() {
    let tamper: [(&str, Tamper); 6] = [
        ("white label added", |h| {
            h.push(("X-Fnchain-White-Label", "1".into()))
        }),
        ("api changed", |h| h[0].1 = "multi.card.pnl".into()),
        ("version changed", |h| h[1].1 = "2".into()),
        ("request id dropped", |h| {
            h.retain(|(k, _)| *k != "X-Request-Id")
        }),
        ("unsigned platform header", |h| {
            h.push(("X-Fnchain-Priority", "1".into()))
        }),
        ("api sent twice", |h| {
            h.push(("x-fnchain-api-id", "multi.chart.render".into()))
        }),
    ];
    for (what, change) in tamper {
        let (mut h, body) = signed_call();
        change(&mut h);
        let (status, out) = post(strict(), CALL, &h, &body);
        assert_eq!(
            (status, code(&out)),
            (403, "internal_only".into()),
            "{what}"
        );
    }
    // A white label that was signed is honoured.
    let (mut h, body) = api();
    h.push(("X-Fnchain-White-Label", "1".into()));
    let sig = sign(CALL, &h, &body);
    h.push((internal::HEADER, sig));
    assert_eq!(post(strict(), CALL, &h, &body).0, 200);
}

#[test]
fn the_old_signature_works_only_with_the_rolling_deploy_switch() {
    let (mut h, body) = api();
    h.push((
        internal::HEADER,
        internal::sign(SECRET, now_ms(), "POST", CALL, "", &body),
    ));
    assert_eq!(post(strict(), CALL, &h, &body).0, 403);
    assert_eq!(post(legacy(), CALL, &h, &body).0, 200);
    // The switch does not weaken v2: a tampered v2 request is still refused.
    let (mut h, body) = signed_call();
    h.push(("X-Fnchain-White-Label", "1".into()));
    assert_eq!(post(legacy(), CALL, &h, &body).0, 403);
}

#[test]
fn a_call_past_its_time_limit_answers_upstream_unavailable() {
    let (h, body) = signed_call();
    let (status, out) = post(hasty(), CALL, &h, &body);
    assert_eq!((status, code(&out)), (503, "upstream_unavailable".into()));
}

#[test]
fn an_unsigned_request_is_refused_before_its_body_is_read() {
    // The host sets no socket timeouts (see `bind`), so a stalled body is held off by refusing any
    // request without a fresh signature before reading its body: only the Workers can upload.
    let addr = hasty().trim_start_matches("http://").to_string();
    let mut s = TcpStream::connect(&addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let head = format!(
        "POST {CALL} HTTP/1.1\r\nhost: {addr}\r\ncontent-length: 4096\r\nconnection: close\r\n\r\n{{\"a\":"
    );
    s.write_all(head.as_bytes()).unwrap();
    let started = Instant::now();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    assert!(out.starts_with("HTTP/1.1 4"), "{out}");
}

#[test]
fn the_host_keeps_accepting_after_an_idle_spell() {
    // Regression: a receive timeout on the listening socket made tiny_http's accept fail after an
    // idle spell, which ended its accept thread and left the host deaf (2026-12-07).
    let base = hasty();
    let addr = base.trim_start_matches("http://").to_string();
    for _ in 0..2 {
        std::thread::sleep(Duration::from_millis(1500));
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(b"GET /health HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\r\n")
            .unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    }
}

#[test]
fn a_job_past_its_time_limit_ends_with_run_timeout() {
    let mut csv = String::from("address,amount\n");
    for i in 0..20_000u64 {
        csv.push_str(&format!(
            "0x{:040x},{}\n",
            u128::from(i) * 7919 + 1,
            1000 + i
        ));
    }
    let head = RunHead {
        api_id: "evm.merkle.distribution".into(),
        api_version: 1,
        request_id: "req_slow_job".into(),
        input: json!({ "upload_id": "upl_big" }),
        uploads: vec![UploadRef {
            id: "upl_big".into(),
            bytes: csv.len() as u64,
        }],
    };
    let mut body = encode_head(&head).unwrap();
    let sig = sign(JOB_RUN_PATH, &[], &body[4..]);
    body.extend_from_slice(csv.as_bytes());
    let (status, out) = post(hasty(), JOB_RUN_PATH, &[(internal::HEADER, sig)], &body);
    assert_eq!(status, 200);
    let frames = FrameReader::new().push(&out).expect("frames");
    match frames.last() {
        Some(Frame::Error { body, .. }) => assert_eq!(body["error"]["code"], "jobs.run_timeout"),
        other => panic!("{other:?}"),
    }
}
