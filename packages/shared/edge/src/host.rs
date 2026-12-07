//! Forwarding heavy calls to the engine host on the VPS (ADR-045).
//!
//! The Workers Free plan gives about 10 ms of CPU per invocation (MEM-045). The catalog marks an
//! API version `"host": "vps"` when it needs more (MEM-046). A domain Worker then forwards the
//! gateway's signed call to `ENGINE_HOST_ORIGIN`, signs it again with `INTERNAL_SECRET`, and
//! relays the answer, so the gateway sees the same response a Worker would have given.
//!
//! With `ENGINE_HOST_ORIGIN` unset (local runs, tests, or an account on a paid plan that wants the
//! compute back) the Worker runs the API itself. When the host does not answer, the call fails
//! with `upstream_unavailable`, which is retryable; a failed call costs no credits (FR-CR-2).

use crate::{internal, now_ms};
use futures::future::{Either, select};
use serde_json::Value;
use snapfzz_shared_core::catalog::{Catalog, Host};
use snapfzz_shared_core::enginewire::CALL_PATH;
use snapfzz_shared_core::error::RemoteError;
use snapfzz_shared_core::{ApiError, codes, hostsig};
use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Response};

/// The Worker var that holds the host origin, with an optional path prefix
/// (`https://containers.snapfzz.com/engine`).
pub const ORIGIN_VAR: &str = "ENGINE_HOST_ORIGIN";
/// How long the host gets to answer one call. The gateway waits 30 s for the Worker.
pub const TIMEOUT_MS: u64 = 25_000;

/// The host origin when it is configured.
pub fn origin(env: &Env) -> Option<String> {
    crate::var(env, ORIGIN_VAR)
        .map(|o| o.trim().trim_end_matches('/').to_string())
        .filter(|o| !o.is_empty())
}

/// Whether the catalog sends this API version to the host.
pub fn wanted(id: &str, major: u32) -> bool {
    Catalog::get().host_of(id, major) == Some(Host::Vps)
}

/// The authority of an origin: what sits between the scheme and the first `/`, `?` or `#`.
fn authority(rest: &str) -> &str {
    rest.split(['/', '?', '#']).next().unwrap_or("")
}

/// Whether an `http://` authority is a loopback address (a port may follow). A host that only
/// starts with one (`127.0.0.1.evil.com`) is not.
fn loopback(authority: &str) -> bool {
    ["127.0.0.1", "localhost", "[::1]"].iter().any(|h| {
        authority
            .strip_prefix(h)
            .is_some_and(|tail| tail.is_empty() || tail.strip_prefix(':').is_some_and(port))
    })
}

fn port(p: &str) -> bool {
    !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit())
}

/// `Ok` when the origin is safe to send a secret to: https, or a loopback address for local runs.
/// An authority with credentials (`user@host`) is refused, as is a host that merely starts like
/// a loopback address.
pub fn check_origin(origin: &str) -> Result<(), ApiError> {
    let safe = if let Some(rest) = origin.strip_prefix("https://") {
        let a = authority(rest);
        !a.is_empty() && !a.contains('@') && !a.contains('\\')
    } else if let Some(rest) = origin.strip_prefix("http://") {
        loopback(authority(rest))
    } else {
        false
    };
    if safe {
        Ok(())
    } else {
        Err(ApiError::internal(format!(
            "{ORIGIN_VAR} must be an https origin"
        )))
    }
}

/// What a Worker relays for an answer of the host: the status and the JSON text. Anything that is
/// not an API answer (a proxy page, a signature refusal, a crash) is `upstream_unavailable`.
pub fn classify(status: u16, text: &str) -> Result<(u16, String), ApiError> {
    let down = || {
        ApiError::new(
            &codes::UPSTREAM_UNAVAILABLE,
            "The engine host did not answer.",
        )
    };
    let body: Value = serde_json::from_str(text).map_err(|_| down())?;
    if (200..300).contains(&status) {
        return Ok((status, text.to_string()));
    }
    // 401 and 403 mean the host refused our signature: that is our fault, not the client's.
    let answer = RemoteError::parse(status, body).is_some() && !matches!(status, 401 | 403);
    if answer {
        Ok((status, text.to_string()))
    } else {
        Err(down())
    }
}

async fn send(
    domain: &str,
    url: &str,
    headers: Headers,
    body: Vec<u8>,
) -> Result<(u16, String, Option<String>), ApiError> {
    let down = |why: String| {
        crate::log(
            domain,
            "host_unreachable",
            serde_json::json!({ "message": why }),
        );
        ApiError::new(
            &codes::UPSTREAM_UNAVAILABLE,
            "The engine host did not answer.",
        )
    };
    let mut init = RequestInit::new();
    let bytes = js_sys_bytes(&body);
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(bytes));
    let req = Request::new_with_init(url, &init).map_err(|e| down(e.to_string()))?;
    let fetch = async {
        let mut res = Fetch::Request(req)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let version = res.headers().get("X-Api-Version").ok().flatten();
        let text = res.text().await.map_err(|e| e.to_string())?;
        Ok::<_, String>((res.status_code(), text, version))
    };
    let timeout = worker::Delay::from(std::time::Duration::from_millis(TIMEOUT_MS));
    futures::pin_mut!(fetch, timeout);
    match select(fetch, timeout).await {
        Either::Left((Ok(r), _)) => Ok(r),
        Either::Left((Err(e), _)) => Err(down(e)),
        Either::Right(_) => Err(down("timeout".into())),
    }
}

fn js_sys_bytes(body: &[u8]) -> worker::wasm_bindgen::JsValue {
    worker::js_sys::Uint8Array::from(body).into()
}

/// The headers of a request to the host: `fields` and the v2 signature over them, the method,
/// the path and the body (`snapfzz_shared_core::hostsig`, ADR-047). A fresh nonce each time, so
/// the host can refuse the same request twice.
pub fn signed_headers(
    secret: &str,
    path: &str,
    fields: &[(&str, &str)],
    body: &[u8],
) -> Result<Headers, ApiError> {
    let nonce = hostsig::nonce(crate::random::<16>()?);
    let sig = hostsig::sign(secret, now_ms(), &nonce, "POST", path, "", fields, body);
    let headers = Headers::new();
    headers
        .set(internal::HEADER, &sig)
        .map_err(crate::internal("header"))?;
    for (k, v) in fields {
        headers.set(k, v).map_err(crate::internal("header"))?;
    }
    Ok(headers)
}

/// The API call being forwarded: which version, for which request, and the account's white label.
pub struct Call<'a> {
    pub id: &'a str,
    pub major: u32,
    pub request_id: &'a str,
    pub white_label: bool,
}

/// Forward a signed call (`body` is the input the gateway sent) and relay the host's answer.
pub async fn forward(
    env: &Env,
    domain: &str,
    origin: &str,
    call: &Call<'_>,
    body: Vec<u8>,
) -> Result<Response, ApiError> {
    let (id, major, request_id, white_label) =
        (call.id, call.major, call.request_id, call.white_label);
    check_origin(origin)?;
    let secret = crate::secret(env, "INTERNAL_SECRET")?;
    let major = major.to_string();
    let mut fields = vec![
        ("content-type", "application/json"),
        ("X-Snapfzz-Api-Id", id),
        ("X-Snapfzz-Api-Version", major.as_str()),
        ("X-Request-Id", request_id),
    ];
    if white_label {
        fields.push((crate::serve::WHITE_LABEL, "1"));
    }
    let headers = signed_headers(&secret, CALL_PATH, &fields, &body)?;
    let (status, text, version) =
        send(domain, &format!("{origin}{CALL_PATH}"), headers, body).await?;
    let (status, text) = classify(status, &text)?;
    let mut res = Response::from_bytes(text.into_bytes())
        .map_err(crate::internal("response"))?
        .with_status(status);
    let h = res.headers_mut();
    for (k, v) in [
        ("content-type", "application/json"),
        ("X-Request-Id", request_id),
        ("X-Snapfzz-Version", snapfzz_shared_core::VERSION),
        ("Cache-Control", "no-store"),
    ] {
        h.set(k, v).map_err(crate::internal("header"))?;
    }
    if let Some(v) = version {
        h.set("X-Api-Version", &v)
            .map_err(crate::internal("header"))?;
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn success_and_api_errors_pass_through() {
        assert_eq!(classify(200, r#"{"a":1}"#).unwrap().0, 200);
        let err = json!({ "error": { "type": "invalid_input", "code": "invalid_input", "message": "x", "retryable": false } });
        assert_eq!(classify(400, &err.to_string()).unwrap().0, 400);
    }

    #[test]
    fn a_refused_signature_or_a_proxy_page_is_upstream_unavailable() {
        let refused = json!({ "error": { "type": "forbidden", "code": "internal_only", "message": "x", "retryable": false } });
        for (status, text) in [
            (403, refused.to_string()),
            (401, refused.to_string()),
            (502, "<html>bad gateway</html>".to_string()),
            (524, String::new()),
            (500, "{}".to_string()),
        ] {
            let e = classify(status, &text).unwrap_err();
            assert_eq!(e.code(), "upstream_unavailable", "{status}");
            assert!(e.def.retryable);
        }
    }

    #[test]
    fn the_origin_must_be_https_or_loopback() {
        assert!(check_origin("https://containers.snapfzz.com/engine").is_ok());
        assert!(check_origin("http://127.0.0.1:8082").is_ok());
        assert!(check_origin("http://containers.snapfzz.com").is_err());
        assert!(check_origin("http://localhost:8082/engine").is_ok());
    }

    #[test]
    fn a_host_that_only_starts_like_loopback_or_hides_behind_credentials_is_refused() {
        for bad in [
            "http://127.0.0.1.evil.com",
            "http://127.0.0.1.evil.com:80/engine",
            "http://localhost.evil.com",
            "http://127.0.0.1@evil.com",
            "http://127.0.0.1:80@evil.com",
            "https://containers.snapfzz.com@evil.com",
            "https://",
            "ftp://containers.snapfzz.com",
            "",
        ] {
            assert!(check_origin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_heavy_apis_are_the_catalogs_choice() {
        assert!(wanted("evm.vm.execute", 1));
        assert!(!wanted("evm.tx.decode", 1));
        assert!(!wanted("evm.vm.execute", 9));
    }
}
