//! Helpers every Worker uses at its edge. Business logic stays in the domain
//! `core` crates; this crate only turns it into HTTP.

use futures::StreamExt;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use snapfzz_shared_core::{ApiError, VERSION, codes, ids, internal, ratelimit, runtime};
use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Response, Url};

/// Largest JSON body the gateway and the chain Workers accept (FR-GW-9).
pub const MAX_BODY: usize = 1024 * 1024;

/// Largest body any other endpoint accepts: sign-in, billing, feedback, internal
/// lookups. Their inputs are a few hundred bytes.
pub const MAX_SMALL_BODY: usize = 64 * 1024;

pub fn now_ms() -> i64 {
    worker::Date::now().as_millis() as i64
}

/// Random bytes from `crypto.getRandomValues`.
pub fn random<const N: usize>() -> Result<[u8; N], ApiError> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b)
        .map_err(|e| ApiError::internal(format!("randomness unavailable: {e}")))?;
    Ok(b)
}

/// The request id from `X-Request-Id`, or a new one.
pub fn request_id(req: &Request) -> String {
    if let Ok(Some(id)) = req.headers().get("X-Request-Id")
        && id.starts_with("req_")
        && id.len() <= 64
    {
        return id;
    }
    new_request_id()
}

pub fn new_request_id() -> String {
    let r: [u8; 10] = random().unwrap_or([0; 10]);
    ids::request_id(now_ms(), &r)
}

/// JSON response with the platform headers.
pub fn json<T: Serialize>(status: u16, body: &T, request_id: &str) -> worker::Result<Response> {
    let mut res = Response::from_json(body)?.with_status(status);
    let h = res.headers_mut();
    h.set("X-Request-Id", request_id)?;
    h.set("X-Snapfzz-Version", VERSION)?;
    h.set("Cache-Control", "no-store")?;
    Ok(res)
}

/// Error response in the FR-GW-5 shape. `internal` and `upstream_unavailable`
/// reach the client with a generic message (see `ApiError::to_json`); their
/// detail is logged here, with the request id and the Worker's `domain`.
pub fn error(err: &ApiError, domain: &str, request_id: &str) -> worker::Result<Response> {
    if err.hides_detail() {
        log(
            domain,
            "error_detail",
            json!({ "code": err.code(), "message": err.message, "request_id": request_id }),
        );
    }
    let mut res = json(err.status(), &err.to_json(Some(request_id)), request_id)?;
    if let Some(s) = err.extra.get("retry_after_s").and_then(Value::as_i64) {
        res.headers_mut().set("Retry-After", &s.to_string())?;
    }
    Ok(res)
}

/// Turn a handler result into a response; unexpected Worker errors become `internal`.
pub fn respond(
    result: Result<Response, ApiError>,
    domain: &str,
    request_id: &str,
) -> worker::Result<Response> {
    match result {
        Ok(r) => Ok(r),
        Err(e) => error(&e, domain, request_id),
    }
}

/// Whether dev behaviour is on (`ENVIRONMENT=dev` and `DEV_MODE=1`). A missing
/// or unknown `ENVIRONMENT`, or `DEV_MODE` outside dev, is an error: the
/// caller must not guess (M1).
pub fn dev_mode(env: &Env) -> Result<bool, ApiError> {
    runtime::dev_mode(
        var(env, "ENVIRONMENT").as_deref(),
        var(env, "DEV_MODE").as_deref(),
    )
    .map_err(|e| ApiError::internal(format!("bad environment: {e}")))
}

/// Refuse to serve with an untrustworthy environment. Called first by every
/// Worker's entry point.
pub fn check_environment(env: &Env) -> Result<(), ApiError> {
    dev_mode(env).map(|_| ())
}

/// A path that is safe to log: the token of a payment link and the
/// credentials-bearing segments are replaced.
pub fn loggable_path(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    let mut out = Vec::with_capacity(parts.len());
    let mut hide_next = false;
    for p in parts {
        if hide_next && !p.is_empty() {
            out.push(":redacted");
            hide_next = false;
            continue;
        }
        hide_next = matches!(p, "pay");
        out.push(p);
    }
    out.join("/")
}

/// Map a `worker::Error` (binding failure, D1 error, …) to `internal`.
pub fn internal<E: std::fmt::Display>(context: &str) -> impl FnOnce(E) -> ApiError + '_ {
    move |e| ApiError::internal(format!("{context}: {e}"))
}

/// Append a chunk unless the body would pass `max`. Returns false when it would.
pub fn push_capped(buf: &mut Vec<u8>, chunk: &[u8], max: usize) -> bool {
    if buf.len().saturating_add(chunk.len()) > max {
        return false;
    }
    buf.extend_from_slice(chunk);
    true
}

/// Read a request body, at most `max` bytes. A `Content-Length` over the limit
/// is refused before anything is read, and a body without one is read as a
/// stream and abandoned at the limit, so a client cannot make the Worker buffer
/// more than `max` (L7).
pub async fn read_body(req: &mut Request, max: usize) -> Result<Vec<u8>, ApiError> {
    let declared = req
        .headers()
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|l| l.parse::<usize>().ok());
    if declared.is_some_and(|n| n > max) {
        return Err(ApiError::of(&codes::BODY_TOO_LARGE));
    }
    let mut stream = match req.stream() {
        Ok(s) => s,
        // A request without a body (GET) has no stream.
        Err(worker::Error::RustError(_)) => return Ok(Vec::new()),
        Err(e) => return Err(ApiError::internal(format!("request body: {e}"))),
    };
    let mut buf = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk =
            chunk.map_err(|_| ApiError::new(&codes::INVALID_JSON, "Body could not be read."))?;
        if !push_capped(&mut buf, &chunk, max) {
            return Err(ApiError::of(&codes::BODY_TOO_LARGE));
        }
    }
    Ok(buf)
}

/// Parse JSON from bytes. An empty body is `{}`.
pub fn parse_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ApiError> {
    if bytes.is_empty() {
        return serde_json::from_slice(b"{}").map_err(ApiError::from);
    }
    serde_json::from_slice(bytes).map_err(ApiError::from)
}

/// Parse a JSON body, at most [`MAX_BODY`] bytes.
pub async fn read_json<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiError> {
    parse_json(&read_body(req, MAX_BODY).await?)
}

/// Parse a JSON body, at most [`MAX_SMALL_BODY`] bytes. For every endpoint that
/// is not an API call.
pub async fn read_small_json<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiError> {
    parse_json(&read_body(req, MAX_SMALL_BODY).await?)
}

/// `Authorization: Bearer <token>`.
pub fn bearer(req: &Request) -> Option<String> {
    let h = req.headers().get("Authorization").ok().flatten()?;
    let t = h
        .strip_prefix("Bearer ")
        .or_else(|| h.strip_prefix("bearer "))?
        .trim();
    (!t.is_empty()).then(|| t.to_string())
}

pub fn secret(env: &Env, name: &str) -> Result<String, ApiError> {
    env.secret(name)
        .map(|s| s.to_string())
        .or_else(|_| env.var(name).map(|v| v.to_string()))
        .map_err(|_| ApiError::internal(format!("missing secret {name}")))
}

pub fn var(env: &Env, name: &str) -> Option<String> {
    env.var(name).ok().map(|v| v.to_string())
}

/// Check the internal signature of a request against the body that was read.
pub fn internal_signed(req: &Request, env: &Env, body: &[u8]) -> bool {
    let Ok(secret) = secret(env, "INTERNAL_SECRET") else {
        return false;
    };
    let header = req
        .headers()
        .get(internal::HEADER)
        .ok()
        .flatten()
        .unwrap_or_default();
    let query = req
        .url()
        .ok()
        .and_then(|u| u.query().map(str::to_string))
        .unwrap_or_default();
    internal::verify(
        &secret,
        now_ms(),
        req.method().as_ref(),
        &req.path(),
        &query,
        body,
        &header,
    )
}

/// Reject calls that do not carry a valid internal signature. For requests
/// without a body: a body that was signed for would not verify here.
pub fn require_internal(req: &Request, env: &Env) -> Result<(), ApiError> {
    if internal_signed(req, env, &[]) {
        Ok(())
    } else {
        Err(ApiError::of(&codes::INTERNAL_ONLY))
    }
}

/// Read the body of an internal call and check its signature, which covers
/// the body. Returns the bytes.
pub async fn read_internal(req: &mut Request, env: &Env, max: usize) -> Result<Vec<u8>, ApiError> {
    let bytes = read_body(req, max).await?;
    if internal_signed(req, env, &bytes) {
        Ok(bytes)
    } else {
        Err(ApiError::of(&codes::INTERNAL_ONLY))
    }
}

/// [`read_internal`], parsed as JSON.
pub async fn read_internal_json<T: DeserializeOwned>(
    req: &mut Request,
    env: &Env,
    max: usize,
) -> Result<T, ApiError> {
    parse_json(&read_internal(req, env, max).await?)
}

/// A signed call to another Worker through a service binding.
pub struct InternalCall<'a> {
    pub binding: &'a str,
    pub method: Method,
    pub path: String,
    pub body: Option<Value>,
    pub headers: Vec<(&'a str, String)>,
}

/// Response of an internal call: status and JSON body (or `null`).
pub struct InternalReply {
    pub status: u16,
    pub body: Value,
    pub headers: Headers,
}

impl InternalReply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    /// Convert a non-2xx reply into an error that keeps the callee's code.
    pub fn into_result(self) -> Result<Value, ApiError> {
        if self.ok() {
            return Ok(self.body);
        }
        Err(remote_error(self.status, &self.body))
    }
}

/// Rebuild an `ApiError` from another Worker's error body. Codes are looked up
/// in the platform registry; unknown codes become `upstream_unavailable`.
pub fn remote_error(status: u16, body: &Value) -> ApiError {
    let code = body
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("");
    let message = body
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("Upstream error")
        .to_string();
    let def = codes::ALL
        .iter()
        .find(|d| d.code == code)
        .copied()
        .unwrap_or(&codes::UPSTREAM_UNAVAILABLE);
    let mut e = ApiError::new(def, message);
    if let Some(f) = body.pointer("/error/field").and_then(Value::as_str) {
        e = e.with_field(f);
    }
    if let Some(obj) = body.get("error").and_then(Value::as_object) {
        for (k, v) in obj {
            if !matches!(
                k.as_str(),
                "type" | "code" | "message" | "field" | "fix" | "docs" | "retryable" | "request_id"
            ) {
                e.extra.insert(k.clone(), v.clone());
            }
        }
    }
    let _ = status;
    e
}

pub async fn call(env: &Env, c: InternalCall<'_>) -> Result<InternalReply, ApiError> {
    let secret = secret(env, "INTERNAL_SECRET")?;
    let fetcher = env
        .service(c.binding)
        .map_err(internal("service binding"))?;
    let headers = Headers::new();
    let m = c.method.to_string();
    let payload = c.body.as_ref().map(Value::to_string);
    let (path, query) = internal::split_query(&c.path);
    let sig = internal::sign(
        &secret,
        now_ms(),
        &m,
        path,
        query,
        payload.as_deref().unwrap_or_default().as_bytes(),
    );
    headers
        .set(internal::HEADER, &sig)
        .map_err(internal("header"))?;
    headers
        .set("Content-Type", "application/json")
        .map_err(internal("header"))?;
    for (k, v) in &c.headers {
        headers.set(k, v).map_err(internal("header"))?;
    }
    let mut init = RequestInit::new();
    init.with_method(c.method).with_headers(headers);
    if let Some(b) = payload {
        init.with_body(Some(b.into()));
    }
    let url = format!("https://{}.internal{}", c.binding.to_lowercase(), c.path);
    let req = Request::new_with_init(&url, &init).map_err(internal("request"))?;
    let mut res = fetcher
        .fetch_request(req)
        .await
        .map_err(|e| ApiError::upstream(format!("{}: {e}", c.binding)))?;
    let status = res.status_code();
    let text = res.text().await.unwrap_or_default();
    let body = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(json!({ "raw": text }))
    };
    Ok(InternalReply {
        status,
        body,
        headers: res.headers().clone(),
    })
}

/// Plain HTTPS request to a third party (payment provider, email).
pub async fn https(
    method: Method,
    url: &str,
    headers: &[(&str, String)],
    body: Option<String>,
) -> Result<(u16, String), ApiError> {
    let h = Headers::new();
    for (k, v) in headers {
        h.set(k, v).map_err(internal("header"))?;
    }
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(h);
    if let Some(b) = body {
        init.with_body(Some(b.into()));
    }
    let u = Url::parse(url).map_err(internal("url"))?;
    let req = Request::new_with_init(u.as_str(), &init).map_err(internal("request"))?;
    let mut res = Fetch::Request(req)
        .send()
        .await
        .map_err(|e| ApiError::upstream(e.to_string()))?;
    let text = res.text().await.unwrap_or_default();
    Ok((res.status_code(), text))
}

/// A GET to a third party we do not trust, such as a client metadata document
/// that a stranger named: no redirects, a time limit and a size limit. Returns
/// the status and at most `max_bytes` of body; a longer body is an error.
pub async fn https_get_limited(
    url: &str,
    accept: &str,
    max_bytes: usize,
    timeout_ms: u64,
) -> Result<(u16, Vec<u8>), ApiError> {
    use futures::future::{Either, select};
    let h = Headers::new();
    h.set("Accept", accept).map_err(internal("header"))?;
    let mut init = RequestInit::new();
    init.with_method(Method::Get)
        .with_headers(h)
        .with_redirect(worker::RequestRedirect::Manual);
    let u = Url::parse(url).map_err(internal("url"))?;
    let req = Request::new_with_init(u.as_str(), &init).map_err(internal("request"))?;
    let fetch = async {
        let mut res = Fetch::Request(req)
            .send()
            .await
            .map_err(|e| ApiError::upstream(e.to_string()))?;
        let declared = res
            .headers()
            .get("Content-Length")
            .ok()
            .flatten()
            .and_then(|l| l.parse::<usize>().ok());
        if declared.is_some_and(|n| n > max_bytes) {
            return Err(ApiError::of(&codes::BODY_TOO_LARGE));
        }
        let status = res.status_code();
        let mut stream = res
            .stream()
            .map_err(|e| ApiError::upstream(e.to_string()))?;
        let mut buf = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| ApiError::upstream(e.to_string()))?;
            if !push_capped(&mut buf, &chunk, max_bytes) {
                return Err(ApiError::of(&codes::BODY_TOO_LARGE));
            }
        }
        Ok((status, buf))
    };
    let timeout = worker::Delay::from(std::time::Duration::from_millis(timeout_ms));
    futures::pin_mut!(fetch, timeout);
    match select(fetch, timeout).await {
        Either::Left((r, _)) => r,
        Either::Right(_) => Err(ApiError::upstream("the remote host did not answer in time")),
    }
}

/// The caller's address as Cloudflare saw it. `None` outside Cloudflare (local dev).
pub fn client_ip(req: &Request) -> Option<String> {
    req.headers()
        .get("CF-Connecting-IP")
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 64)
}

/// Per-address limit with a Workers Rate Limiting binding (`[[ratelimits]]`).
/// The binding counts per Cloudflare location and is approximate and permissive,
/// so it stops floods from one address, not exact accounting. Without the
/// binding (local dev), without an address, or when the binding errors, the
/// call is let through: the limit is a guard, not a gate.
pub async fn limit_ip(env: &Env, binding: &str, req: &Request) -> Result<(), ApiError> {
    let (Some(ip), Ok(limiter)) = (client_ip(req), env.rate_limiter(binding)) else {
        return Ok(());
    };
    match limiter.limit(ip).await {
        Ok(o) if !o.success => {
            Err(ApiError::of(&codes::RATE_LIMITED).with("retry_after_s", RETRY_AFTER_IP_S))
        }
        _ => Ok(()),
    }
}

/// Seconds a client is told to wait after the per-address limit (the binding's
/// period is 10 or 60 seconds).
pub const RETRY_AFTER_IP_S: i64 = 10;

/// Count one hit of `name` for `who` in a fixed window held in KV `KEYS`, or
/// say how long until the window ends. A soft limit (see `ratelimit`): it
/// stops floods, it is not exact. `Err(retry_after_s)` when over `limit`.
pub async fn rate_limit(
    env: &Env,
    name: &str,
    who: &str,
    limit: i64,
    window_s: i64,
) -> Result<(), i64> {
    let now = now_ms();
    let (index, left) = ratelimit::window(now, window_s);
    let key = ratelimit::key(name, who, index);
    let Ok(kv) = env.kv("KEYS") else {
        // Without the store there is nothing to count with; the other limits still apply.
        return Ok(());
    };
    let count: i64 = kv
        .get(&key)
        .text()
        .await
        .ok()
        .flatten()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    if !ratelimit::allows(count, limit) {
        return Err(left);
    }
    // KV keeps a key at least 60 seconds.
    if let Ok(put) = kv.put(&key, (count + 1).to_string()) {
        let _ = put.expiration_ttl((left as u64).max(60)).execute().await;
    }
    Ok(())
}

/// One structured log line. Never pass request or response payloads.
pub fn log(domain: &str, event: &str, fields: Value) {
    let mut line = json!({ "domain": domain, "event": event, "ts": now_ms(), "version": VERSION });
    if let (Some(l), Value::Object(f)) = (line.as_object_mut(), fields) {
        l.extend(f);
    }
    worker::console_log!("{}", line);
}

/// D1 helpers: typed parameters and error mapping.
pub mod serve;

pub mod d1 {
    use serde::de::DeserializeOwned;
    use snapfzz_shared_core::ApiError;
    use worker::wasm_bindgen::JsValue;
    use worker::{D1Database, D1PreparedStatement};

    /// A bound parameter. Integers go to D1 as numbers (exact below 2^53).
    pub enum P<'a> {
        S(&'a str),
        I(i64),
        Null,
    }

    impl P<'_> {
        fn js(&self) -> JsValue {
            match self {
                P::S(s) => JsValue::from_str(s),
                P::I(i) => JsValue::from_f64(*i as f64),
                P::Null => JsValue::NULL,
            }
        }
    }

    impl<'a> From<&'a str> for P<'a> {
        fn from(s: &'a str) -> Self {
            P::S(s)
        }
    }
    impl<'a> From<&'a String> for P<'a> {
        fn from(s: &'a String) -> Self {
            P::S(s.as_str())
        }
    }
    impl From<i64> for P<'_> {
        fn from(i: i64) -> Self {
            P::I(i)
        }
    }
    impl<'a> From<Option<&'a str>> for P<'a> {
        fn from(o: Option<&'a str>) -> Self {
            o.map_or(P::Null, P::S)
        }
    }
    impl From<Option<i64>> for P<'_> {
        fn from(o: Option<i64>) -> Self {
            o.map_or(P::Null, P::I)
        }
    }

    fn err(e: worker::Error) -> ApiError {
        ApiError::internal(format!("d1: {e}"))
    }

    pub fn stmt(
        db: &D1Database,
        sql: &str,
        params: &[P<'_>],
    ) -> Result<D1PreparedStatement, ApiError> {
        let vals: Vec<JsValue> = params.iter().map(P::js).collect();
        db.prepare(sql).bind(&vals).map_err(err)
    }

    pub async fn first<T: DeserializeOwned>(
        db: &D1Database,
        sql: &str,
        params: &[P<'_>],
    ) -> Result<Option<T>, ApiError> {
        stmt(db, sql, params)?.first::<T>(None).await.map_err(err)
    }

    pub async fn all<T: DeserializeOwned>(
        db: &D1Database,
        sql: &str,
        params: &[P<'_>],
    ) -> Result<Vec<T>, ApiError> {
        stmt(db, sql, params)?
            .all()
            .await
            .map_err(err)?
            .results::<T>()
            .map_err(err)
    }

    /// Run a write; returns rows changed.
    pub async fn run(db: &D1Database, sql: &str, params: &[P<'_>]) -> Result<i64, ApiError> {
        let r = stmt(db, sql, params)?.run().await.map_err(err)?;
        Ok(r.meta()
            .map_err(err)?
            .and_then(|m| m.changes)
            .map_or(0, |c| c as i64))
    }

    /// Run statements atomically (D1 batch is one transaction).
    pub async fn batch(db: &D1Database, stmts: Vec<D1PreparedStatement>) -> Result<(), ApiError> {
        db.batch(stmts).await.map_err(err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_are_cut_off_at_the_limit() {
        let mut buf = Vec::new();
        assert!(push_capped(&mut buf, b"abc", 5));
        assert!(push_capped(&mut buf, b"de", 5), "exactly the limit fits");
        assert!(!push_capped(&mut buf, b"f", 5), "one more byte does not");
        assert_eq!(buf, b"abcde", "a refused chunk is not kept");
        assert!(!push_capped(&mut Vec::new(), &[0u8; 6], 5));
        assert!(
            push_capped(&mut vec![0u8; 2], &[0u8; 1], usize::MAX),
            "no overflow near usize::MAX"
        );
        assert!(
            push_capped(&mut Vec::new(), &[], 0),
            "an empty chunk always fits"
        );
    }

    #[test]
    fn payment_link_tokens_are_not_logged() {
        assert_eq!(
            loggable_path("/v1/pay/abc.def/checkout"),
            "/v1/pay/:redacted/checkout"
        );
        assert_eq!(loggable_path("/v1/pay/abc.def"), "/v1/pay/:redacted");
        assert_eq!(loggable_path("/v1/billing/orders"), "/v1/billing/orders");
        assert_eq!(loggable_path("/v1/pay"), "/v1/pay");
        assert_eq!(loggable_path("/"), "/");
    }
}
