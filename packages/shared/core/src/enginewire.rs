//! The wire format between a Worker and the engine host on the VPS (ADR-045).
//!
//! `POST /internal/call` is the same contract as a Worker's own `/internal/call` and needs no
//! format of its own. A job run is a stream in both directions, so it has one:
//!
//! - **Request body** (`POST /internal/jobs/run`): `u32` big-endian length of the head, the head
//!   (`RunHead`, JSON), then the bytes of each upload named in the head, in order. The
//!   `X-Fnchain-Internal` signature covers the head (its bytes are the signed body), so a replay
//!   cannot change the job, the API or the sizes of the uploads.
//! - **Response body**: frames, `u8` type, `u32` big-endian length, payload. The host sends the
//!   result file as it is written (`Create`, many `Data`, `Finish`) and ends with `Summary` or
//!   `Error`. The Worker keeps writing to R2, D1 and billing; the host holds no credentials for them.

use crate::ApiError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const JOB_RUN_PATH: &str = "/internal/jobs/run";
/// Checks a job input on the host and answers its plan `{units, uploads}`, for a job API the
/// jobs Worker does not carry itself (its engine is only on the host).
pub const JOB_VALIDATE_PATH: &str = "/internal/jobs/validate";
pub const CALL_PATH: &str = "/internal/call";
/// Content type of a job-run response.
pub const STREAM_TYPE: &str = "application/vnd.fnchain.job-stream";
/// Largest head the host reads.
pub const MAX_HEAD: usize = 1024 * 1024;
/// Largest frame payload either side accepts.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;
/// Seconds between `Ping` frames.
pub const PING_SECS: u64 = 15;
/// Result bytes per `Data` frame.
pub const DATA_CHUNK: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadRef {
    pub id: String,
    pub bytes: u64,
}

/// What the host needs to run one job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunHead {
    pub api_id: String,
    pub api_version: u32,
    pub request_id: String,
    pub input: Value,
    /// Uploads whose bytes follow the head, in this order.
    #[serde(default)]
    pub uploads: Vec<UploadRef>,
}

/// The first bytes of a request body: the head and its length prefix.
pub fn encode_head(head: &RunHead) -> Result<Vec<u8>, ApiError> {
    let json = serde_json::to_vec(head)
        .map_err(|e| ApiError::internal(format!("encode job head: {e}")))?;
    let mut out = Vec::with_capacity(4 + json.len());
    out.extend_from_slice(&(json.len() as u32).to_be_bytes());
    out.extend_from_slice(&json);
    Ok(out)
}

/// A message from the host to the Worker.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// The job opened its result file.
    Create {
        content_type: String,
        ext: String,
    },
    Data(Vec<u8>),
    /// The result file is complete; `rows` records are in it.
    Finish {
        rows: u64,
    },
    Progress(u8),
    /// Sent every few seconds while the job computes, so a proxy between the Worker and the host
    /// (Cloudflare closes a response that stays silent for 100 seconds) keeps the stream open.
    Ping,
    /// The job succeeded; this is its summary.
    Summary(Value),
    /// The job failed: the HTTP status and the error body (FR-GW-5 shape) a Worker would have sent.
    Error {
        status: u16,
        body: Value,
    },
}

const CREATE: u8 = b'C';
const DATA: u8 = b'D';
const FINISH: u8 = b'F';
const PROGRESS: u8 = b'P';
const PING: u8 = b'K';
const SUMMARY: u8 = b'S';
const ERROR: u8 = b'E';

fn json_bytes(v: &Value) -> Vec<u8> {
    v.to_string().into_bytes()
}

pub fn encode_frame(frame: &Frame) -> Vec<u8> {
    let (kind, payload): (u8, Vec<u8>) = match frame {
        Frame::Create { content_type, ext } => (
            CREATE,
            json_bytes(&serde_json::json!({ "content_type": content_type, "ext": ext })),
        ),
        Frame::Data(bytes) => (DATA, bytes.clone()),
        Frame::Finish { rows } => (FINISH, json_bytes(&serde_json::json!({ "rows": rows }))),
        Frame::Progress(p) => (PROGRESS, vec![*p]),
        Frame::Ping => (PING, Vec::new()),
        Frame::Summary(v) => (SUMMARY, json_bytes(v)),
        Frame::Error { status, body } => (
            ERROR,
            json_bytes(&serde_json::json!({ "status": status, "body": body })),
        ),
    };
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(kind);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&payload);
    out
}

fn decode_frame(kind: u8, payload: &[u8]) -> Result<Frame, String> {
    let json = || serde_json::from_slice::<Value>(payload).map_err(|e| format!("frame JSON: {e}"));
    Ok(match kind {
        CREATE => {
            let v = json()?;
            Frame::Create {
                content_type: v["content_type"].as_str().unwrap_or_default().into(),
                ext: v["ext"].as_str().unwrap_or_default().into(),
            }
        }
        DATA => Frame::Data(payload.to_vec()),
        FINISH => Frame::Finish {
            rows: json()?["rows"].as_u64().unwrap_or(0),
        },
        PROGRESS => Frame::Progress(payload.first().copied().unwrap_or(0).min(100)),
        PING => Frame::Ping,
        SUMMARY => Frame::Summary(json()?),
        ERROR => {
            let v = json()?;
            Frame::Error {
                status: v["status"].as_u64().unwrap_or(500) as u16,
                body: v["body"].clone(),
            }
        }
        other => return Err(format!("unknown frame type {other}")),
    })
}

/// Rebuilds frames from the pieces a network stream delivers.
#[derive(Debug, Default)]
pub struct FrameReader {
    buf: Vec<u8>,
}

impl FrameReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add bytes; return every frame now complete. An error means the stream is corrupt.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Frame>, String> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        let mut at = 0;
        while self.buf.len() - at >= 5 {
            let len = u32::from_be_bytes([
                self.buf[at + 1],
                self.buf[at + 2],
                self.buf[at + 3],
                self.buf[at + 4],
            ]) as usize;
            if len > MAX_FRAME {
                return Err(format!("frame of {len} bytes is over the limit"));
            }
            if self.buf.len() - at < 5 + len {
                break;
            }
            out.push(decode_frame(self.buf[at], &self.buf[at + 5..at + 5 + len])?);
            at += 5 + len;
        }
        self.buf.drain(..at);
        Ok(out)
    }

    /// Bytes of an unfinished frame still waiting.
    pub fn pending(&self) -> usize {
        self.buf.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn all() -> Vec<Frame> {
        vec![
            Frame::Create {
                content_type: "text/csv".into(),
                ext: "csv".into(),
            },
            Frame::Data(vec![1, 2, 3]),
            Frame::Progress(40),
            Frame::Ping,
            Frame::Finish { rows: 9 },
            Frame::Summary(json!({ "rows": 9 })),
            Frame::Error {
                status: 503,
                body: json!({ "error": { "code": "upstream_unavailable" } }),
            },
        ]
    }

    #[test]
    fn frames_round_trip_in_any_split() {
        let bytes: Vec<u8> = all().iter().flat_map(encode_frame).collect();
        for step in [1, 2, 5, 7, bytes.len()] {
            let mut r = FrameReader::new();
            let mut got = Vec::new();
            for piece in bytes.chunks(step) {
                got.extend(r.push(piece).unwrap());
            }
            assert_eq!(got, all(), "split {step}");
            assert_eq!(r.pending(), 0);
        }
    }

    #[test]
    fn corrupt_streams_are_refused() {
        let mut r = FrameReader::new();
        assert!(r.push(&[b'Z', 0, 0, 0, 0]).is_err(), "unknown type");
        let mut r = FrameReader::new();
        assert!(r.push(&[b'D', 0xff, 0xff, 0xff, 0xff]).is_err(), "too long");
        let mut r = FrameReader::new();
        assert!(r.push(&[b'S', 0, 0, 0, 1, b'{']).is_err(), "bad JSON");
    }

    #[test]
    fn the_head_is_length_prefixed() {
        let head = RunHead {
            api_id: "evm.merkle.distribution".into(),
            api_version: 1,
            request_id: "req_1".into(),
            input: json!({ "upload_id": "upl_1" }),
            uploads: vec![UploadRef {
                id: "upl_1".into(),
                bytes: 10,
            }],
        };
        let bytes = encode_head(&head).unwrap();
        let n = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        assert_eq!(n, bytes.len() - 4);
        assert_eq!(
            serde_json::from_slice::<RunHead>(&bytes[4..]).unwrap(),
            head
        );
    }
}
