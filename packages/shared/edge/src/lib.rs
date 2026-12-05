//! Helpers every Worker uses at its edge. Business logic stays in the domain
//! `core` crates; this crate only turns it into HTTP.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use snapfzz_shared_core::{ApiError, VERSION, codes, ids, internal};
use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Response, Url};

/// Largest JSON body a Worker accepts (FR-GW-9).
pub const MAX_BODY: usize = 1024 * 1024;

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

/// Error response in the FR-GW-5 shape.
pub fn error(err: &ApiError, request_id: &str) -> worker::Result<Response> {
    let mut res = json(err.status(), &err.to_json(Some(request_id)), request_id)?;
    if let Some(s) = err.extra.get("retry_after_s").and_then(Value::as_i64) {
        res.headers_mut().set("Retry-After", &s.to_string())?;
    }
    Ok(res)
}

/// Turn a handler result into a response; unexpected Worker errors become `internal`.
pub fn respond(result: Result<Response, ApiError>, request_id: &str) -> worker::Result<Response> {
    match result {
        Ok(r) => Ok(r),
        Err(e) => error(&e, request_id),
    }
}

/// Map a `worker::Error` (binding failure, D1 error, …) to `internal`.
pub fn internal<E: std::fmt::Display>(context: &str) -> impl FnOnce(E) -> ApiError + '_ {
    move |e| ApiError::internal(format!("{context}: {e}"))
}

/// Parse a JSON body, at most [`MAX_BODY`] bytes.
pub async fn read_json<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiError> {
    let bytes = req
        .bytes()
        .await
        .map_err(|e| ApiError::new(&codes::INVALID_JSON, e.to_string()))?;
    if bytes.len() > MAX_BODY {
        return Err(ApiError::of(&codes::BODY_TOO_LARGE));
    }
    if bytes.is_empty() {
        return serde_json::from_slice(b"{}").map_err(ApiError::from);
    }
    serde_json::from_slice(&bytes).map_err(ApiError::from)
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

/// Reject calls that do not carry a valid internal signature.
pub fn require_internal(req: &Request, env: &Env) -> Result<(), ApiError> {
    let secret = secret(env, "INTERNAL_SECRET")?;
    let header = req
        .headers()
        .get(internal::HEADER)
        .ok()
        .flatten()
        .unwrap_or_default();
    let path = req.path();
    let method = req.method().to_string();
    if internal::verify(&secret, now_ms(), &method, &path, &header) {
        Ok(())
    } else {
        Err(ApiError::of(&codes::INTERNAL_ONLY))
    }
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
    let sig = internal::sign(&secret, now_ms(), &m, &c.path);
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
    if let Some(b) = &c.body {
        init.with_body(Some(b.to_string().into()));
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
