//! `POST /internal/jobs/run`: the compute step of a job, for the jobs Worker (ADR-045).
//!
//! The request body is the head (job, input, upload sizes) and then the bytes of each upload; the
//! signature covers the head. The answer is a stream of frames (`snapfzz_shared_core::enginewire`):
//! the result file as the job writes it, then the summary or the error. The host keeps no state and
//! holds no R2, D1 or billing credentials.
//!
//! The uploads are read into memory before the job starts (a job takes at most 64 MiB of them,
//! `MAX_UPLOAD_BYTES`), because a response cannot start while a request is still being read.
//! The result is not buffered: it is sent as the job writes it.

use crate::call::{ctx, error_reply};
use crate::limits::Deadline;
use crate::{Body, Config, Reply, Request};
use futures::future::LocalBoxFuture;
use serde_json::json;
use snapfzz_jobs_core::{errors as job_errors, flow::MAX_UPLOAD_BYTES};
use snapfzz_shared_core::enginewire::{
    DATA_CHUNK, Frame, JOB_RUN_PATH, MAX_HEAD, PING_SECS, RunHead, STREAM_TYPE, encode_frame,
};
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_engine::{Chunks, JobIo, Output};
use std::collections::BTreeMap;
use std::io::Read;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

/// Frames the job may run ahead of a slow reader.
const QUEUE: usize = 16;

fn read_exact(r: &mut dyn Read, n: usize) -> Result<Vec<u8>, ApiError> {
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf)
        .map_err(|_| ApiError::new(&codes::INVALID_JSON, "The request body ended early."))?;
    Ok(buf)
}

/// The head, checked against the signature, and the uploads that follow it.
pub fn read_request(
    cfg: &Config,
    req: &Request,
    body: &mut dyn Read,
) -> Result<(RunHead, BTreeMap<String, Vec<u8>>), ApiError> {
    let len = u32::from_be_bytes(
        read_exact(body, 4)?
            .try_into()
            .map_err(|_| ApiError::internal("head length"))?,
    ) as usize;
    if len > MAX_HEAD {
        return Err(ApiError::of(&codes::BODY_TOO_LARGE));
    }
    let head_bytes = read_exact(body, len)?;
    req.check_signature(cfg, &head_bytes)?;
    let head: RunHead = serde_json::from_slice(&head_bytes)?;
    // A sum that overflows is too large, not a small number.
    let total = head
        .uploads
        .iter()
        .try_fold(0u64, |sum, u| sum.checked_add(u.bytes));
    if total.is_none_or(|t| t > MAX_UPLOAD_BYTES) {
        return Err(ApiError::of(&job_errors::UPLOAD_TOO_LARGE));
    }
    let mut uploads = BTreeMap::new();
    for u in &head.uploads {
        uploads.insert(u.id.clone(), read_exact(body, u.bytes as usize)?);
    }
    Ok((head, uploads))
}

struct UploadChunks {
    data: Vec<u8>,
    at: usize,
}

impl Chunks for UploadChunks {
    fn next(&mut self) -> LocalBoxFuture<'_, Result<Option<Vec<u8>>, ApiError>> {
        let end = (self.at + DATA_CHUNK).min(self.data.len());
        let part = (self.at < end).then(|| self.data[self.at..end].to_vec());
        self.at = end;
        Box::pin(async move { Ok(part) })
    }
}

/// Where the frames go. A send fails when the Worker hung up, which ends the job.
#[derive(Clone)]
struct Sink(SyncSender<Vec<u8>>);

impl Sink {
    fn send(&self, frame: &Frame) -> Result<(), ApiError> {
        self.0
            .send(encode_frame(frame))
            .map_err(|_| ApiError::internal("the jobs Worker closed the stream"))
    }
}

struct StreamOutput(Sink);

impl Output for StreamOutput {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> LocalBoxFuture<'a, Result<(), ApiError>> {
        let sent = bytes
            .chunks(DATA_CHUNK)
            .try_for_each(|c| self.0.send(&Frame::Data(c.to_vec())));
        Box::pin(async move { sent })
    }
    fn finish(self: Box<Self>, rows: u64) -> LocalBoxFuture<'static, Result<(), ApiError>> {
        let sent = self.0.send(&Frame::Finish { rows });
        Box::pin(async move { sent })
    }
}

/// The job's I/O on the host: uploads from the request, the result and progress to the stream.
struct StreamIo {
    uploads: Rc<BTreeMap<String, Vec<u8>>>,
    sink: Sink,
}

impl JobIo for StreamIo {
    fn open_upload(&self, id: &str) -> LocalBoxFuture<'static, Result<Box<dyn Chunks>, ApiError>> {
        let found = self.uploads.get(id).cloned();
        let id = id.to_string();
        Box::pin(async move {
            found
                .map(|data| Box::new(UploadChunks { data, at: 0 }) as Box<dyn Chunks>)
                .ok_or_else(|| {
                    ApiError::invalid("upload_id", format!("Upload {id} was not found."))
                })
        })
    }
    fn create_output(
        &self,
        content_type: &str,
        ext: &str,
    ) -> LocalBoxFuture<'static, Result<Box<dyn Output>, ApiError>> {
        let sink = self.sink.clone();
        let sent = sink.send(&Frame::Create {
            content_type: content_type.into(),
            ext: ext.into(),
        });
        Box::pin(async move { sent.map(|_| Box::new(StreamOutput(sink)) as Box<dyn Output>) })
    }
    fn progress(&self, percent: u8) -> LocalBoxFuture<'static, ()> {
        let _ = self.sink.send(&Frame::Progress(percent));
        Box::pin(async {})
    }
}

/// Reads frames from the job thread; the end of the channel is the end of the body. At `until`
/// the body ends with a `jobs.run_timeout` error frame, whatever the job is doing: the stream
/// closes, so the job's next write fails and it stops (limits.rs).
struct FrameBody {
    rx: Receiver<Vec<u8>>,
    pending: Vec<u8>,
    at: usize,
    until: Instant,
    ended: bool,
    request_id: String,
}

impl FrameBody {
    fn new(rx: Receiver<Vec<u8>>, limit: Duration, request_id: String) -> Self {
        FrameBody {
            rx,
            pending: Vec::new(),
            at: 0,
            until: Instant::now() + limit,
            ended: false,
            request_id,
        }
    }

    fn time_out(&mut self) {
        self.ended = true;
        crate::log("job_timeout", json!({ "request_id": self.request_id }));
        let e = ApiError::of(&job_errors::RUN_TIMEOUT);
        self.pending = encode_frame(&Frame::Error {
            status: e.status(),
            body: e.to_json(Some(&self.request_id)),
        });
        self.at = 0;
    }
}

impl Read for FrameBody {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.at >= self.pending.len() {
            if self.ended {
                return Ok(0);
            }
            let wait = self.until.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(wait) {
                Ok(next) => {
                    self.pending = next;
                    self.at = 0;
                }
                Err(RecvTimeoutError::Timeout) => self.time_out(),
                Err(RecvTimeoutError::Disconnected) => return Ok(0),
            }
        }
        let n = out.len().min(self.pending.len() - self.at);
        out[..n].copy_from_slice(&self.pending[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// Run the job on its own thread and return the stream of its frames.
fn start(cfg: Config, head: RunHead, uploads: BTreeMap<String, Vec<u8>>, rid: String) -> Reply {
    let (tx, rx) = sync_channel::<Vec<u8>>(QUEUE);
    let request_id = rid.clone();
    let request_id_body = rid.clone();
    let limit = cfg.limits.job_timeout;
    let done = Arc::new(AtomicBool::new(false));
    let beat = (Sink(tx.clone()), done.clone());
    std::thread::spawn(move || {
        let (sink, done) = beat;
        let tick = Duration::from_millis(250);
        let mut waited = Duration::ZERO;
        while !done.load(Ordering::Relaxed) {
            std::thread::sleep(tick);
            waited += tick;
            if waited >= Duration::from_secs(PING_SECS) {
                waited = Duration::ZERO;
                if sink.send(&Frame::Ping).is_err() {
                    break;
                }
            }
        }
    });
    std::thread::spawn(move || {
        let sink = Sink(tx);
        let last = match run_job(&cfg, &head, uploads, &rid, &sink) {
            Ok(summary) => Frame::Summary(summary),
            Err(e) => Frame::Error {
                status: e.status(),
                body: e.to_json(Some(&rid)),
            },
        };
        if let Frame::Error { body, .. } = &last {
            crate::log(
                "job_failed",
                json!({ "api": head.api_id, "request_id": rid, "error": body["error"]["code"] }),
            );
        }
        let _ = sink.send(&last);
        done.store(true, Ordering::Relaxed);
    });
    Reply {
        status: 200,
        headers: vec![
            ("content-type".into(), STREAM_TYPE.into()),
            ("X-Request-Id".into(), request_id),
            ("Cache-Control".into(), "no-store".into()),
        ],
        body: Body::Stream(Box::new(FrameBody::new(rx, limit, request_id_body))),
    }
}

fn run_job(
    cfg: &Config,
    head: &RunHead,
    uploads: BTreeMap<String, Vec<u8>>,
    rid: &str,
    sink: &Sink,
) -> Result<serde_json::Value, ApiError> {
    let engines = crate::engines();
    let api = engines
        .iter()
        .find_map(|e| e.get(&head.api_id, head.api_version))
        .filter(|a| a.is_job())
        .ok_or_else(|| ApiError::of(&codes::API_NOT_AVAILABLE))?;
    let io = StreamIo {
        uploads: Rc::new(uploads),
        sink: sink.clone(),
    };
    crate::log("job_run", json!({ "api": head.api_id, "request_id": rid }));
    futures::executor::block_on(api.job_run(head.input.clone(), ctx(cfg, rid), Rc::new(io)))
}

/// The whole request: read the head and uploads, then stream the job.
pub fn handle(cfg: &Config, req: &Request, body: &mut dyn Read, rid: &str) -> Reply {
    debug_assert_eq!(req.path, JOB_RUN_PATH);
    // The head and the uploads must arrive within `limits.job_body`.
    let mut body = Deadline::new(body, cfg.limits.job_body);
    match read_request(cfg, req, &mut body) {
        Ok((head, uploads)) => start(cfg.clone(), head, uploads, rid.to_string()),
        Err(e) => error_reply(&e, rid),
    }
}
