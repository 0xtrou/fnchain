//! Run the compute step of a heavy job on the engine host (ADR-045).
//!
//! The Worker keeps everything that needs a credential: it reads the uploads from R2 and streams
//! them to the host, writes the result the host streams back into R2, and updates D1, credits and
//! raw events as for any job. The host sees only the job input, the uploads and the internal
//! signature. A job whose version the catalog marks `"host": "vps"` goes here when
//! `ENGINE_HOST_ORIGIN` is set; otherwise it runs in the Worker.

use crate::{DOMAIN, r2::R2Io};
use futures::StreamExt;
use futures::stream::{self, LocalBoxStream};
use serde_json::Value;
use snapfzz_shared_core::enginewire::{
    Frame, FrameReader, JOB_RUN_PATH, JOB_VALIDATE_PATH, RunHead, STREAM_TYPE, UploadRef,
    encode_head,
};
use snapfzz_shared_core::{ApiError, ErrorDef, codes, internal};
use snapfzz_shared_edge::{self as edge, host};
use snapfzz_shared_engine::{Api, JobIo, JobPlan, Output};
use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Response};

type Bytes = Result<Vec<u8>, worker::Error>;

/// Every error code a job on the host can return: the platform's and each domain's.
fn registries() -> Vec<&'static [&'static ErrorDef]> {
    vec![
        codes::ALL,
        snapfzz_jobs_core::errors::ALL,
        snapfzz_evm_core::errors::ALL,
        snapfzz_util_core::errors::ALL,
    ]
}

/// The registered error for a code the host sent. A code that is not registered is the host's
/// fault, so it is `upstream_unavailable`: retryable, and the credits go back.
pub fn error_from(code: &str, message: &str) -> ApiError {
    let def = registries()
        .into_iter()
        .flat_map(|r| r.iter().copied())
        .find(|d| d.code == code);
    match def {
        Some(def) => ApiError::new(def, message),
        None => ApiError::new(
            &codes::UPSTREAM_UNAVAILABLE,
            "The engine host failed the job.",
        ),
    }
}

/// The origin to run `api_id@major` on, when the catalog wants the host and one is configured.
pub fn origin_for(env: &Env, api_id: &str, major: u32) -> Option<String> {
    host::wanted(api_id, major)
        .then(|| host::origin(env))
        .flatten()
}

fn down(why: impl std::fmt::Display) -> ApiError {
    edge::log(
        DOMAIN,
        "host_unreachable",
        serde_json::json!({ "message": why.to_string() }),
    );
    ApiError::new(
        &codes::UPSTREAM_UNAVAILABLE,
        "The engine host did not answer.",
    )
}

/// The request body: the head, then each upload as R2 delivers it.
fn body_stream(head: Vec<u8>, uploads: Vec<worker::ByteStream>) -> LocalBoxStream<'static, Bytes> {
    let mut all: LocalBoxStream<'static, Bytes> =
        stream::once(async move { Ok(head) }).boxed_local();
    for u in uploads {
        all = all.chain(u).boxed_local();
    }
    all
}

async fn request(
    env: &Env,
    origin: &str,
    request_id: &str,
    head: &RunHead,
    streams: Vec<worker::ByteStream>,
) -> Result<Response, ApiError> {
    host::check_origin(origin)?;
    let secret = edge::secret(env, "INTERNAL_SECRET")?;
    let encoded = encode_head(head)?;
    // The signature covers the head (without its length prefix), not the uploads that follow.
    let sig = internal::sign(
        &secret,
        edge::now_ms(),
        "POST",
        JOB_RUN_PATH,
        "",
        &encoded[4..],
    );
    let headers = Headers::new();
    for (k, v) in [
        (internal::HEADER, sig.as_str()),
        ("content-type", "application/octet-stream"),
        ("X-Request-Id", request_id),
    ] {
        headers.set(k, v).map_err(edge::internal("header"))?;
    }
    let body = Response::from_stream(body_stream(encoded, streams))
        .map_err(edge::internal("request body"))?;
    let web: worker::web_sys::Response = body.into();
    let stream = web
        .body()
        .ok_or_else(|| ApiError::internal("request body stream"))?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(stream.into()));
    let req = Request::new_with_init(&format!("{origin}{JOB_RUN_PATH}"), &init).map_err(down)?;
    let res = Fetch::Request(req).send().await.map_err(down)?;
    let typed = res
        .headers()
        .get("content-type")
        .ok()
        .flatten()
        .is_some_and(|t| t.starts_with(STREAM_TYPE));
    if res.status_code() != 200 || !typed {
        return Err(down(format!("status {}", res.status_code())));
    }
    Ok(res)
}

/// Where the frames of the host's answer go: the job's own I/O.
struct Replay<'a> {
    io: &'a R2Io,
    output: Option<Box<dyn Output>>,
    summary: Option<Value>,
}

impl Replay<'_> {
    async fn apply(&mut self, frame: Frame) -> Result<(), ApiError> {
        match frame {
            Frame::Create { content_type, ext } => {
                self.output = Some(self.io.create_output(&content_type, &ext).await?);
            }
            Frame::Data(bytes) => match self.output.as_mut() {
                Some(out) => out.write(&bytes).await?,
                None => return Err(down("data before the result file was opened")),
            },
            Frame::Finish { rows } => match self.output.take() {
                Some(out) => out.finish(rows).await?,
                None => return Err(down("finish before the result file was opened")),
            },
            Frame::Progress(p) => self.io.progress(p).await,
            Frame::Ping => {}
            Frame::Summary(v) => self.summary = Some(v),
            Frame::Error { body, .. } => {
                let e = &body["error"];
                return Err(error_from(
                    e["code"].as_str().unwrap_or_default(),
                    e["message"].as_str().unwrap_or_default(),
                ));
            }
        }
        Ok(())
    }
}

/// A job to run on the host. `local` is the API when this Worker carries its engine too; a job
/// API whose engine lives only on the host is checked there.
pub struct HostJob<'a> {
    pub origin: &'a str,
    pub request_id: &'a str,
    pub api_id: &'a str,
    pub major: u32,
    pub local: Option<&'a Api>,
}

/// The plan of `input` for `api_id@major`, from the host (`POST /internal/jobs/validate`).
pub async fn validate(
    env: &Env,
    origin: &str,
    request_id: &str,
    api_id: &str,
    major: u32,
    input: &Value,
) -> Result<JobPlan, ApiError> {
    host::check_origin(origin)?;
    let secret = edge::secret(env, "INTERNAL_SECRET")?;
    let body = input.to_string().into_bytes();
    let sig = internal::sign(
        &secret,
        edge::now_ms(),
        "POST",
        JOB_VALIDATE_PATH,
        "",
        &body,
    );
    let headers = Headers::new();
    for (k, v) in [
        (internal::HEADER, sig.as_str()),
        ("content-type", "application/json"),
        ("X-Snapfzz-Api-Id", api_id),
        ("X-Snapfzz-Api-Version", &major.to_string()),
        ("X-Request-Id", request_id),
    ] {
        headers.set(k, v).map_err(edge::internal("header"))?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(js_sys_body(body)));
    let req =
        Request::new_with_init(&format!("{origin}{JOB_VALIDATE_PATH}"), &init).map_err(down)?;
    let mut res = Fetch::Request(req).send().await.map_err(down)?;
    let status = res.status_code();
    let reply: Value = res.json().await.map_err(down)?;
    if status != 200 {
        let e = &reply["error"];
        return Err(error_from(
            e["code"].as_str().unwrap_or_default(),
            e["message"].as_str().unwrap_or_default(),
        ));
    }
    let units = reply["units"]
        .as_i64()
        .ok_or_else(|| down("the plan has no units"))?;
    let uploads = reply["uploads"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|u| u.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    Ok(JobPlan { units, uploads })
}

fn js_sys_body(bytes: Vec<u8>) -> worker::wasm_bindgen::JsValue {
    worker::js_sys::Uint8Array::from(bytes.as_slice()).into()
}

/// Run a job on the host with `input`; the result file goes to `io` as the host sends it.
pub async fn run(env: &Env, job: &HostJob<'_>, input: Value, io: &R2Io) -> Result<Value, ApiError> {
    let (origin, request_id) = (job.origin, job.request_id);
    let plan = match job.local {
        Some(api) => api.job_validate(&input)?,
        None => validate(env, origin, request_id, job.api_id, job.major, &input).await?,
    };
    let mut refs = Vec::new();
    let mut streams = Vec::new();
    for id in &plan.uploads {
        let (stream, bytes) = io.upload_stream(id).await?;
        refs.push(UploadRef {
            id: id.clone(),
            bytes,
        });
        streams.push(stream);
    }
    let head = RunHead {
        api_id: job.api_id.to_string(),
        api_version: job.major,
        request_id: request_id.to_string(),
        input,
        uploads: refs,
    };
    let mut res = request(env, origin, request_id, &head, streams).await?;
    let mut body = res.stream().map_err(down)?;
    let mut reader = FrameReader::new();
    let mut replay = Replay {
        io,
        output: None,
        summary: None,
    };
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(down)?;
        for frame in reader.push(&chunk).map_err(down)? {
            replay.apply(frame).await?;
        }
    }
    match (replay.summary, replay.output) {
        (Some(summary), None) => Ok(summary),
        _ => Err(down("the stream ended before the job finished")),
    }
}

#[cfg(test)]
mod tests {
    use super::error_from;

    #[test]
    fn registered_codes_keep_their_meaning_and_unknown_ones_are_retryable() {
        let e = error_from("evm.invalid_hex", "bad");
        assert_eq!(e.code(), "evm.invalid_hex");
        assert!(!e.def.retryable);
        let e = error_from("jobs.upload_not_found", "x");
        assert_eq!(e.code(), "jobs.upload_not_found");
        let e = error_from("made.up", "x");
        assert_eq!(e.code(), "upstream_unavailable");
        assert!(e.def.retryable);
    }
}
