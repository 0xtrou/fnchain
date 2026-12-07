//! The engine host answers what the golden vectors say, over real HTTP, for every API the
//! catalog puts on the host (`"host": "vps"`, ADR-045), and refuses what is not signed.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use snapfzz_engine_host::native::now_ms;
use snapfzz_engine_host::{Config, engines, server};
use snapfzz_shared_core::catalog::{Catalog, Host};
use snapfzz_shared_core::enginewire::{
    Frame, FrameReader, JOB_RUN_PATH, RunHead, STREAM_TYPE, UploadRef, encode_head,
};
use snapfzz_shared_core::{hostsig, internal};
use std::io::Read;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

const SECRET: &str = "host-test-secret";

fn base() -> &'static str {
    static BASE: OnceLock<String> = OnceLock::new();
    BASE.get_or_init(|| {
        let cfg = Config {
            listen: "127.0.0.1:0".into(),
            secret: SECRET.into(),
            toolchain_origin: "http://127.0.0.1:9".into(),
            threads: 4,
            accept_v1: false,
            limits: Default::default(),
        };
        server::serve_for_tests(cfg).expect("start the host")
    })
}

/// A fresh nonce: the host refuses one it has seen.
fn nonce() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "{:016x}{:016x}",
        now_ms() as u64,
        N.fetch_add(1, Ordering::Relaxed)
    )
}

/// The v2 signature a Worker sends (ADR-047) over `headers` and `body`.
fn sign(secret: &str, path: &str, headers: &[(&str, String)], body: &[u8]) -> String {
    let h: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    hostsig::sign(secret, now_ms(), &nonce(), "POST", path, "", &h, body)
}

struct Answer {
    status: u16,
    content_type: String,
    api_version: Option<String>,
    body: Vec<u8>,
}

fn send(path: &str, headers: &[(&str, String)], body: Vec<u8>) -> Answer {
    let mut req = ureq::post(&format!("{}{path}", base()));
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let res = match req.send_bytes(&body) {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(e) => panic!("{path}: {e}"),
    };
    let status = res.status();
    let content_type = res.content_type().to_string();
    let api_version = res.header("X-Api-Version").map(str::to_string);
    let mut out = Vec::new();
    res.into_reader()
        .read_to_end(&mut out)
        .expect("read answer");
    Answer {
        status,
        content_type,
        api_version,
        body: out,
    }
}

fn call(id: &str, major: u32, signed: bool, body: &[u8]) -> Answer {
    call_as(id, major, signed, false, body)
}

/// A call as the gateway sends it for an account with the `white_label` perk when `white_label`.
fn call_as(id: &str, major: u32, signed: bool, white_label: bool, body: &[u8]) -> Answer {
    let mut headers = vec![
        ("X-Snapfzz-Api-Id", id.to_string()),
        ("X-Snapfzz-Api-Version", major.to_string()),
        ("content-type", "application/json".to_string()),
    ];
    if white_label {
        headers.push(("X-Snapfzz-White-Label", "1".to_string()));
    }
    if signed {
        let sig = sign(SECRET, "/internal/call", &headers, body);
        headers.push((internal::HEADER, sig));
    }
    send("/internal/call", &headers, body.to_vec())
}

fn json_of(a: &Answer) -> Value {
    serde_json::from_slice(&a.body).unwrap_or_else(|_| panic!("not JSON: {:?}", a.body))
}

fn id_and_major(tag: &str) -> (String, u32) {
    let (id, version) = tag.split_once('@').expect("id@version");
    let major = version.split('.').next().and_then(|m| m.parse().ok());
    (id.to_string(), major.expect("major"))
}

fn on_host(tag: &str) -> bool {
    let (id, major) = id_and_major(tag);
    Catalog::get().host_of(&id, major) == Some(Host::Vps)
}

fn white_label(v: &Value) -> bool {
    v.pointer("/ctx/white_label").and_then(Value::as_bool) == Some(true)
}

fn offline(v: &Value) -> bool {
    v.get("rpc").is_none() && v.get("tools").is_none()
}

/// Every API the catalog puts on the host, so a heavy API cannot be added without a test.
fn delegated() -> Vec<(String, bool, Vec<Value>)> {
    let mut out = Vec::new();
    for e in engines() {
        for api in e.apis().filter(|a| on_host(&a.tag())) {
            out.push((api.tag(), api.is_job(), api.examples()));
        }
    }
    out
}

#[test]
fn the_catalog_puts_the_heavy_apis_on_the_host() {
    let tags: Vec<String> = delegated().into_iter().map(|(t, _, _)| t).collect();
    for id in [
        "evm.vm.execute",
        "evm.bls.aggregate",
        "evm.contract.diagram",
        "evm.natspec.docs",
        "evm.storage.diff",
        "evm.uniswap-v4.hook-salt",
        "evm.lp.optimize",
        "evm.lp.backtest",
        "evm.merkle.distribution",
        "evm.logs.export",
    ] {
        assert!(
            tags.iter().any(|t| t.starts_with(&format!("{id}@"))),
            "{id}"
        );
    }
}

#[test]
fn call_answers_equal_the_golden_vectors() {
    let mut checked = 0;
    for (tag, job, vectors) in delegated() {
        if job {
            continue;
        }
        let (id, major) = id_and_major(&tag);
        for v in vectors.iter().filter(|v| offline(v)) {
            let body = serde_json::to_vec(&v["input"]).unwrap();
            let a = call_as(&id, major, true, white_label(v), &body);
            let name = v["name"].as_str().unwrap_or("unnamed");
            assert_eq!(a.content_type, "application/json", "{tag} {name}");
            let mut got = json_of(&a);
            if a.status == 200 {
                // Image and file fields are pinned by their SHA-256 (`output_digest`).
                snapfzz_shared_engine::strip_digests(v, &mut got)
                    .unwrap_or_else(|e| panic!("{tag} {name}: {e}"));
            }
            match (v.get("output"), v.get("error").and_then(Value::as_str)) {
                (Some(want), _) => {
                    assert_eq!(a.status, 200, "{tag} {name}: {got}");
                    assert_eq!(&got, want, "{tag} {name}");
                    assert_eq!(a.api_version.as_deref(), Some(tag.as_str()), "{tag} {name}");
                }
                (None, Some(code)) => {
                    assert_eq!(got["error"]["code"], code, "{tag} {name}: {got}");
                    assert!(a.status >= 400, "{tag} {name}");
                    assert!(got["error"]["request_id"].is_string(), "{tag} {name}");
                }
                _ => panic!("{tag} {name}: vector has neither output nor error"),
            }
            checked += 1;
        }
    }
    assert!(checked >= 40, "only {checked} vectors ran");
}

#[test]
fn unsigned_and_tampered_calls_are_refused() {
    let body = br#"{"signatures":[]}"#;
    let unsigned = call("evm.bls.aggregate", 1, false, body);
    assert_eq!(unsigned.status, 403);
    assert_eq!(json_of(&unsigned)["error"]["code"], "internal_only");
    let api = || {
        vec![
            ("X-Snapfzz-Api-Id", "evm.bls.aggregate".to_string()),
            ("X-Snapfzz-Api-Version", "1".to_string()),
        ]
    };
    // Signed for another body.
    let mut tampered = api();
    tampered.push((
        internal::HEADER,
        sign(SECRET, "/internal/call", &api(), b"{}"),
    ));
    assert_eq!(send("/internal/call", &tampered, body.to_vec()).status, 403);
    // Signed with another secret.
    let mut wrong = api();
    wrong.push((
        internal::HEADER,
        sign("other", "/internal/call", &api(), body),
    ));
    assert_eq!(send("/internal/call", &wrong, body.to_vec()).status, 403);
    // The old signature, without the headers and the nonce, is refused.
    let mut v1 = api();
    v1.push((
        internal::HEADER,
        internal::sign(SECRET, now_ms(), "POST", "/internal/call", "", body),
    ));
    assert_eq!(send("/internal/call", &v1, body.to_vec()).status, 403);
}

#[test]
fn unknown_apis_and_versions_use_the_worker_codes() {
    let a = call("evm.nope.nothing", 1, true, b"{}");
    assert_eq!(json_of(&a)["error"]["code"], "api_not_available");
    let a = call("evm.bls.aggregate", 9, true, b"{}");
    assert_eq!(json_of(&a)["error"]["code"], "api_version_not_found");
    let a = call("evm.bls.aggregate", 1, true, b"not json");
    assert_eq!(json_of(&a)["error"]["code"], "invalid_json");
}

#[test]
fn health_needs_no_signature() {
    let res = ureq::get(&format!("{}/health", base())).call().unwrap();
    let v: Value = res.into_json().unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["domain"], "host");
}

fn job_request(tag: &str, v: &Value, signed: bool) -> Answer {
    let (id, major) = id_and_major(tag);
    let uploads: Vec<(String, String)> = v
        .get("uploads")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, t)| (k.clone(), t.as_str().unwrap_or_default().to_string()))
                .collect()
        })
        .unwrap_or_default();
    let head = RunHead {
        api_id: id,
        api_version: major,
        request_id: "req_host_test".into(),
        input: v["input"].clone(),
        uploads: uploads
            .iter()
            .map(|(id, t)| UploadRef {
                id: id.clone(),
                bytes: t.len() as u64,
            })
            .collect(),
    };
    let mut body = encode_head(&head).unwrap();
    let sig = sign(SECRET, JOB_RUN_PATH, &[], &body[4..]);
    for (_, t) in &uploads {
        body.extend_from_slice(t.as_bytes());
    }
    let headers = if signed {
        vec![(internal::HEADER, sig)]
    } else {
        Vec::new()
    };
    send(JOB_RUN_PATH, &headers, body)
}

/// The result file and the final frame of a job stream.
fn frames(a: &Answer) -> (Vec<u8>, Frame) {
    assert_eq!(a.status, 200);
    assert_eq!(a.content_type, STREAM_TYPE);
    let mut reader = FrameReader::new();
    let all = reader.push(&a.body).expect("frames");
    assert_eq!(reader.pending(), 0, "the stream ended inside a frame");
    let mut file = Vec::new();
    let mut finished = false;
    for f in &all {
        match f {
            Frame::Data(b) => file.extend_from_slice(b),
            Frame::Finish { .. } => finished = true,
            _ => {}
        }
    }
    let last = all.last().cloned().expect("a final frame");
    if matches!(last, Frame::Summary(_)) {
        assert!(finished, "a summary without a finished result file");
    }
    (file, last)
}

fn dataset_matches(want: &Value, text: &str) -> bool {
    match want {
        Value::String(t) => t == text,
        Value::Array(lines) => {
            let have: Vec<Value> = text
                .lines()
                .map(|l| serde_json::from_str(l).unwrap_or(Value::String(l.into())))
                .collect();
            have == *lines
        }
        _ => false,
    }
}

#[test]
fn job_runs_equal_the_golden_vectors() {
    let mut ok = 0;
    let mut failed = 0;
    let mut with_uploads = 0;
    for (tag, job, vectors) in delegated() {
        if !job {
            continue;
        }
        // A job does not carry the white label perk (the jobs Worker sends none), so the
        // white-label job vectors are covered by `verify_vectors` only.
        for v in vectors.iter().filter(|v| offline(v) && !white_label(v)) {
            let name = v["name"].as_str().unwrap_or("unnamed");
            let (file, last) = frames(&job_request(&tag, v, true));
            match (
                &last,
                v.get("output"),
                v.get("error").and_then(Value::as_str),
            ) {
                (Frame::Summary(s), Some(want), _) => {
                    assert_eq!(s, want, "{tag} {name}");
                    if let Some(hash) = v.get("dataset_sha256").and_then(Value::as_str) {
                        // A binary result file (a PDF) is pinned by its SHA-256.
                        let have = hex::encode(Sha256::digest(&file));
                        assert_eq!(have, hash, "{tag} {name}: result file differs");
                    } else {
                        let text = String::from_utf8(file).unwrap();
                        assert!(
                            dataset_matches(&v["dataset"], &text),
                            "{tag} {name}: dataset differs\n{text}"
                        );
                    }
                    ok += 1;
                    with_uploads += usize::from(v.get("uploads").is_some());
                }
                (Frame::Error { body, .. }, None, Some(code)) => {
                    assert_eq!(body["error"]["code"], code, "{tag} {name}");
                    failed += 1;
                }
                other => panic!("{tag} {name}: {other:?}"),
            }
        }
    }
    assert!(
        ok >= 10 && failed >= 3,
        "ran {ok} ok and {failed} failing jobs"
    );
    assert!(with_uploads >= 1, "no job with an upload ran");
}

#[test]
fn a_job_run_needs_the_signature_and_a_whole_body() {
    let (tag, _, vectors) = delegated()
        .into_iter()
        .find(|(t, j, _)| *j && t.starts_with("evm.merkle.distribution@"))
        .unwrap();
    let v = vectors
        .iter()
        .find(|v| v.get("uploads").is_some() && v.get("output").is_some())
        .unwrap();
    let a = job_request(&tag, v, false);
    assert_eq!(a.status, 403);
    assert_eq!(json_of(&a)["error"]["code"], "internal_only");

    // The head promises more upload bytes than the body holds.
    let head = RunHead {
        api_id: "evm.merkle.distribution".into(),
        api_version: 1,
        request_id: "req_short".into(),
        input: json!({ "upload_id": "upl_x" }),
        uploads: vec![UploadRef {
            id: "upl_x".into(),
            bytes: 1000,
        }],
    };
    let mut body = encode_head(&head).unwrap();
    let sig = sign(SECRET, JOB_RUN_PATH, &[], &body[4..]);
    body.extend_from_slice(b"short");
    let a = send(JOB_RUN_PATH, &[(internal::HEADER, sig)], body);
    assert!(a.status >= 400, "{}", a.status);
}

#[test]
fn a_signed_route_without_a_fresh_header_is_refused_before_the_body_is_read() {
    for path in ["/internal/call", JOB_RUN_PATH, "/internal/jobs/validate"] {
        // No header, a stale one and one that is not a timestamp.
        let stale = format!("{}.{}", now_ms() - 3_600_000, "00");
        let stale_v2 = hostsig::sign(
            SECRET,
            now_ms() - 3_600_000,
            &nonce(),
            "POST",
            path,
            "",
            &[],
            b"",
        );
        for headers in [
            vec![],
            vec![(internal::HEADER, stale)],
            vec![(internal::HEADER, stale_v2)],
            vec![(internal::HEADER, "x.y".to_string())],
        ] {
            let a = send(path, &headers, vec![b'{'; 2048]);
            assert_eq!(a.status, 403, "{path}");
            assert_eq!(json_of(&a)["error"]["code"], "internal_only");
        }
    }
}

#[test]
fn upload_sizes_that_overflow_or_pass_the_cap_are_refused_before_any_allocation() {
    for sizes in [vec![u64::MAX, 2], vec![40 << 20, 40 << 20], vec![u64::MAX]] {
        let head = RunHead {
            api_id: "evm.merkle.distribution".into(),
            api_version: 1,
            request_id: "req_big".into(),
            input: json!({ "upload_id": "upl_x" }),
            uploads: sizes
                .iter()
                .enumerate()
                .map(|(i, bytes)| UploadRef {
                    id: format!("upl_{i}"),
                    bytes: *bytes,
                })
                .collect(),
        };
        let body = encode_head(&head).unwrap();
        let sig = sign(SECRET, JOB_RUN_PATH, &[], &body[4..]);
        let a = send(JOB_RUN_PATH, &[(internal::HEADER, sig)], body);
        assert_eq!(a.status, 413, "{sizes:?}");
        assert_eq!(json_of(&a)["error"]["code"], "jobs.upload_too_large");
    }
}

#[test]
fn a_big_job_streams_its_result_in_pieces() {
    // 20,000 recipients: the CSV upload is about 1 MB and the result file several MB.
    let mut csv = String::from("address,amount\n");
    for i in 0..20_000u64 {
        csv.push_str(&format!(
            "0x{:040x},{}\n",
            u128::from(i) * 7919 + 1,
            1000 + i
        ));
    }
    let v = json!({ "input": { "upload_id": "upl_big" }, "uploads": { "upl_big": csv } });
    let a = job_request("evm.merkle.distribution@1.0.0", &v, true);
    let (file, last) = frames(&a);
    let Frame::Summary(s) = last else {
        panic!("{last:?}")
    };
    assert_eq!(s["leaf_count"], 20_000, "{s}");
    let lines = String::from_utf8(file).unwrap().lines().count();
    assert_eq!(lines, 20_000);
}
