use super::*;

const S: &str = "secret";
const N: &str = "0123456789abcdef0123456789abcdef";
const P: &str = "/internal/call";

fn owned(h: &[(&str, &str)]) -> Vec<(String, String)> {
    h.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn base() -> Vec<(&'static str, &'static str)> {
    vec![
        ("content-type", "application/json"),
        ("X-Fnchain-Api-Id", "multi.invoice.render"),
        ("X-Fnchain-Api-Version", "1"),
        ("X-Request-Id", "req_abc"),
    ]
}

fn check(headers: &[(String, String)], method: &str, body: &[u8], now: i64) -> Result<(), Refused> {
    let req = Incoming {
        method,
        path: P,
        query: "",
        headers,
    };
    verify(S, now, &req, body).map(|_| ())
}

fn signed(extra: &[(&str, &str)], body: &[u8]) -> Vec<(String, String)> {
    let mut h = base();
    h.extend_from_slice(extra);
    let sig = sign(S, 1_000, N, "POST", P, "", &h, body);
    let mut out = owned(&h);
    out.push((HEADER.to_string(), sig));
    out
}

#[test]
fn a_signed_request_verifies_and_gives_its_nonce() {
    let h = signed(&[("X-Fnchain-White-Label", "1")], b"{}");
    let req = Incoming {
        method: "POST",
        path: P,
        query: "",
        headers: &h,
    };
    let parts = verify(S, 1_500, &req, b"{}").unwrap();
    assert_eq!((parts.ts, parts.nonce), (1_000, N));
}

#[test]
fn every_behaviour_header_is_covered() {
    let h = signed(&[], b"{}");
    assert_eq!(check(&h, "POST", b"{}", 1_000), Ok(()));
    // Adding the white label to a request signed without it.
    let mut added = h.clone();
    added.push(("X-Fnchain-White-Label".into(), "1".into()));
    assert_eq!(
        check(&added, "POST", b"{}", 1_000),
        Err(Refused::BadSignature)
    );
    // Dropping it from a request signed with it.
    let with = signed(&[("X-Fnchain-White-Label", "1")], b"{}");
    let dropped: Vec<_> = with
        .iter()
        .filter(|(k, _)| k != "X-Fnchain-White-Label")
        .cloned()
        .collect();
    assert_eq!(
        check(&dropped, "POST", b"{}", 1_000),
        Err(Refused::BadSignature)
    );
    // Changing the API, the version or the request id.
    for (name, value) in [
        ("X-Fnchain-Api-Id", "evm.vm.execute"),
        ("X-Fnchain-Api-Version", "2"),
        ("X-Request-Id", "req_other"),
    ] {
        let changed: Vec<_> = h
            .iter()
            .map(|(k, v)| {
                if k == name {
                    (k.clone(), value.to_string())
                } else {
                    (k.clone(), v.clone())
                }
            })
            .collect();
        assert_eq!(
            check(&changed, "POST", b"{}", 1_000),
            Err(Refused::BadSignature),
            "{name}"
        );
    }
    // The method, the body.
    assert_eq!(check(&h, "PUT", b"{}", 1_000), Err(Refused::BadSignature));
    assert_eq!(
        check(&h, "POST", b"{\"a\":1}", 1_000),
        Err(Refused::BadSignature)
    );
}

#[test]
fn header_names_match_in_any_case_and_values_are_trimmed() {
    let h = signed(&[], b"");
    let lower: Vec<_> = h
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), format!(" {v} ")))
        .collect();
    assert_eq!(check(&lower, "post", b"", 1_000), Ok(()));
}

#[test]
fn unsigned_platform_headers_and_duplicates_are_refused() {
    let mut h = signed(&[], b"{}");
    h.push(("X-Fnchain-Priority".into(), "1".into()));
    assert_eq!(
        check(&h, "POST", b"{}", 1_000),
        Err(Refused::Unsigned("x-fnchain-priority".into()))
    );
    let mut h = signed(&[], b"{}");
    h.push(("x-fnchain-api-id".into(), "evm.vm.execute".into()));
    assert_eq!(
        check(&h, "POST", b"{}", 1_000),
        Err(Refused::Duplicate("x-fnchain-api-id".into()))
    );
    let mut h = signed(&[], b"{}");
    let sig = h.last().unwrap().clone();
    h.push(sig);
    assert!(matches!(
        check(&h, "POST", b"{}", 1_000),
        Err(Refused::Duplicate(_))
    ));
    // Headers outside the platform prefix are not the host's business.
    let mut h = signed(&[], b"{}");
    h.push(("cf-ray".into(), "x".into()));
    assert_eq!(check(&h, "POST", b"{}", 1_000), Ok(()));
}

#[test]
fn stale_malformed_v1_and_wrong_secret_values_are_refused() {
    let h = signed(&[], b"{}");
    assert_eq!(
        check(&h, "POST", b"{}", 1_000 + MAX_SKEW_MS + 1),
        Err(Refused::Stale)
    );
    let v1 = crate::internal::sign(S, 1_000, "POST", P, "", b"{}");
    let mut old = owned(&base());
    old.push((HEADER.into(), v1));
    assert_eq!(check(&old, "POST", b"{}", 1_000), Err(Refused::Malformed));
    assert_eq!(
        check(&owned(&base()), "POST", b"{}", 1_000),
        Err(Refused::Missing)
    );
    let req = Incoming {
        method: "POST",
        path: P,
        query: "",
        headers: &h,
    };
    assert_eq!(
        verify("other", 1_000, &req, b"{}").map(|_| ()),
        Err(Refused::BadSignature)
    );
    assert_eq!(
        verify("", 1_000, &req, b"{}").map(|_| ()),
        Err(Refused::BadSignature)
    );
    for bad in [
        "v2.1000.short.ab",
        "v2.x.0123456789abcdef0123456789abcdef.00",
        "v3.1000.0123456789abcdef0123456789abcdef.00",
        "",
    ] {
        assert!(parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn freshness_is_read_from_the_header_alone() {
    let v = sign(S, 10_000, N, "POST", P, "", &[], b"");
    assert!(fresh(&v, 10_000 + MAX_SKEW_MS));
    assert!(!fresh(&v, 10_000 + MAX_SKEW_MS + 1));
    assert!(!fresh("1000.abcdef", 1_000));
}

/// The message other implementations build (scripts/engine-timing.ts signs it in TypeScript).
#[test]
fn known_answer() {
    let v = sign(
        "secret",
        1_700_000_000_000,
        N,
        "post",
        "/internal/call",
        "",
        &[
            ("x-fnchain-api-id", "evm.vm.execute"),
            ("x-fnchain-api-version", "1"),
        ],
        b"{}",
    );
    let body = hex::encode(Sha256::digest(b"{}"));
    let msg = format!(
        "fnchain-host-v2\n1700000000000\n{N}\nPOST\n/internal/call\n\n{body}\n\
         x-fnchain-api-id=evm.vm.execute\nx-fnchain-api-version=1\nx-fnchain-white-label\nx-request-id\n"
    );
    assert_eq!(
        v,
        format!("v2.1700000000000.{N}.{}", mac("secret", &msg).unwrap())
    );
}
