//! R2 side of a job: uploads read in chunks, the result written in order as a
//! multipart object (a result may be much larger than the Worker's memory).

use crate::store;
use fnchain_jobs_core::flow;
use fnchain_shared_core::{ApiError, codes};
use fnchain_shared_edge as edge;
use fnchain_shared_engine::{Chunks, JobIo, Output};
use futures::StreamExt;
use futures::future::LocalBoxFuture;
use std::cell::RefCell;
use std::rc::Rc;
use worker::{Bucket, D1Database, HttpMetadata, MultipartUpload, UploadedPart};

/// Every part but the last is at least 5 MiB (R2's minimum); 8 MiB keeps memory bounded.
const PART: usize = 8 * 1024 * 1024;

/// What the finished result file turned out to be.
#[derive(Debug, Clone)]
pub struct Stored {
    pub key: String,
    pub content_type: String,
    pub bytes: u64,
    pub rows: u64,
}

pub struct R2Io {
    pub bucket: Bucket,
    pub db: Rc<D1Database>,
    pub account_id: String,
    pub mode: String,
    pub job_id: String,
    pub stored: Rc<RefCell<Option<Stored>>>,
}

fn r2_err(what: &str) -> impl FnOnce(worker::Error) -> ApiError + '_ {
    move |e| ApiError::internal(format!("r2 {what}: {e}"))
}

struct R2Chunks {
    stream: worker::ByteStream,
}

impl Chunks for R2Chunks {
    fn next(&mut self) -> LocalBoxFuture<'_, Result<Option<Vec<u8>>, ApiError>> {
        Box::pin(async move {
            match self.stream.next().await {
                None => Ok(None),
                Some(Ok(b)) => Ok(Some(b)),
                Some(Err(e)) => Err(ApiError::internal(format!("r2 read: {e}"))),
            }
        })
    }
}

struct R2Output {
    bucket: Bucket,
    key: String,
    content_type: String,
    buf: Vec<u8>,
    total: u64,
    upload: Option<MultipartUpload>,
    parts: Vec<UploadedPart>,
    sink: Rc<RefCell<Option<Stored>>>,
}

impl R2Output {
    fn meta(&self) -> HttpMetadata {
        HttpMetadata {
            content_type: Some(self.content_type.clone()),
            content_language: None,
            content_disposition: None,
            content_encoding: None,
            cache_control: Some("private, no-store".into()),
            cache_expiry: None,
        }
    }

    async fn push_part(&mut self, bytes: Vec<u8>) -> Result<(), ApiError> {
        if self.upload.is_none() {
            let u = self
                .bucket
                .create_multipart_upload(self.key.clone())
                .http_metadata(self.meta())
                .execute()
                .await
                .map_err(r2_err("create multipart"))?;
            self.upload = Some(u);
        }
        let n = (self.parts.len() + 1) as u16;
        let part = self
            .upload
            .as_ref()
            .ok_or_else(|| ApiError::internal("multipart upload missing"))?
            .upload_part(n, bytes)
            .await
            .map_err(r2_err("upload part"))?;
        self.parts.push(part);
        Ok(())
    }

    async fn write_all(&mut self, bytes: &[u8]) -> Result<(), ApiError> {
        self.total += bytes.len() as u64;
        self.buf.extend_from_slice(bytes);
        while self.buf.len() >= PART {
            let rest = self.buf.split_off(PART);
            let part = std::mem::replace(&mut self.buf, rest);
            self.push_part(part).await?;
        }
        Ok(())
    }

    async fn close(mut self, rows: u64) -> Result<(), ApiError> {
        if self.upload.is_none() {
            let body = std::mem::take(&mut self.buf);
            self.bucket
                .put(self.key.clone(), body)
                .http_metadata(self.meta())
                .execute()
                .await
                .map_err(r2_err("put"))?;
        } else {
            let last = std::mem::take(&mut self.buf);
            if !last.is_empty() {
                self.push_part(last).await?;
            }
            let parts = std::mem::take(&mut self.parts);
            if let Some(u) = self.upload.take() {
                u.complete(parts).await.map_err(r2_err("complete"))?;
            }
        }
        *self.sink.borrow_mut() = Some(Stored {
            key: self.key.clone(),
            content_type: self.content_type.clone(),
            bytes: self.total,
            rows,
        });
        Ok(())
    }
}

impl Output for R2Output {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> LocalBoxFuture<'a, Result<(), ApiError>> {
        Box::pin(self.write_all(bytes))
    }
    fn finish(self: Box<Self>, rows: u64) -> LocalBoxFuture<'static, Result<(), ApiError>> {
        Box::pin((*self).close(rows))
    }
}

impl R2Io {
    /// An upload as a byte stream, and its size. The host runs a job from this
    /// (`host.rs`); `open_upload` hands the same stream to a job that runs here.
    pub fn upload_stream(
        &self,
        id: &str,
    ) -> LocalBoxFuture<'static, Result<(worker::ByteStream, u64), ApiError>> {
        let (bucket, db) = (self.bucket.clone(), self.db.clone());
        let (account, mode, id) = (self.account_id.clone(), self.mode.clone(), id.to_string());
        Box::pin(async move {
            let missing = || {
                ApiError::new(
                    &fnchain_jobs_core::errors::UPLOAD_NOT_FOUND,
                    "Upload not found.",
                )
                .with_field("upload_id")
            };
            let (r2_key, _) = store::upload(&db, &id, &account, &mode, edge::now_ms())
                .await?
                .ok_or_else(missing)?;
            let obj = bucket
                .get(r2_key)
                .execute()
                .await
                .map_err(r2_err("get upload"))?
                .ok_or_else(missing)?;
            let size = obj.size();
            let stream = obj
                .body()
                .ok_or_else(|| ApiError::internal("r2 object has no body"))?
                .stream()
                .map_err(r2_err("stream upload"))?;
            Ok((stream, size))
        })
    }
}

impl JobIo for R2Io {
    fn open_upload(&self, id: &str) -> LocalBoxFuture<'static, Result<Box<dyn Chunks>, ApiError>> {
        let opened = self.upload_stream(id);
        Box::pin(async move {
            let (stream, _) = opened.await?;
            Ok(Box::new(R2Chunks { stream }) as Box<dyn Chunks>)
        })
    }

    fn create_output(
        &self,
        content_type: &str,
        ext: &str,
    ) -> LocalBoxFuture<'static, Result<Box<dyn Output>, ApiError>> {
        let out = R2Output {
            bucket: self.bucket.clone(),
            key: flow::result_key(&self.account_id, &self.job_id, ext),
            content_type: content_type.to_string(),
            buf: Vec::new(),
            total: 0,
            upload: None,
            parts: Vec::new(),
            sink: self.stored.clone(),
        };
        Box::pin(async move { Ok(Box::new(out) as Box<dyn Output>) })
    }

    fn progress(&self, percent: u8) -> LocalBoxFuture<'static, ()> {
        let (db, id) = (self.db.clone(), self.job_id.clone());
        Box::pin(async move {
            // Best effort: a failed progress write never fails the job.
            let _ = store::progress(&db, &id, i64::from(percent.min(100)), edge::now_ms()).await;
        })
    }
}

/// Records in an upload, counted as it streams by: its lines, without a header line
/// (a first line that does not start with `0x`) and without blank ones.
#[derive(Default)]
struct LineCount {
    lines: i64,
    started: bool,
    header: bool,
    in_line: bool,
}

impl LineCount {
    fn feed(&mut self, chunk: &[u8]) {
        for &b in chunk {
            if !self.started {
                self.started = true;
                self.header = b != b'0';
            }
            match b {
                b'\n' => {
                    if self.in_line {
                        self.lines += 1;
                    }
                    self.in_line = false;
                }
                b'\r' | b' ' => {}
                _ => self.in_line = true,
            }
        }
    }
    fn rows(&self) -> i64 {
        (self.lines + i64::from(self.in_line) - i64::from(self.header)).max(0)
    }
}

/// Stream an uploaded body into R2 as a multipart object. Returns its size in
/// bytes and its number of records.
pub async fn store_stream(
    bucket: &Bucket,
    key: &str,
    mut stream: worker::ByteStream,
    max: u64,
) -> Result<(u64, i64), ApiError> {
    let mut count = LineCount::default();
    let sink = Rc::new(RefCell::new(None));
    let mut out = R2Output {
        bucket: bucket.clone(),
        key: key.to_string(),
        content_type: "application/octet-stream".into(),
        buf: Vec::new(),
        total: 0,
        upload: None,
        parts: Vec::new(),
        sink,
    };
    while let Some(chunk) = stream.next().await {
        let chunk = chunk
            .map_err(|_| ApiError::new(&codes::INVALID_JSON, "The upload could not be read."))?;
        if out.total + chunk.len() as u64 > max {
            if let Some(u) = out.upload.as_ref() {
                let _ = u.abort().await;
            }
            return Err(ApiError::of(&fnchain_jobs_core::errors::UPLOAD_TOO_LARGE));
        }
        count.feed(&chunk);
        out.write_all(&chunk).await?;
    }
    let total = out.total;
    out.close(0).await?;
    Ok((total, count.rows()))
}

#[cfg(test)]
mod tests {
    use super::LineCount;

    fn rows(parts: &[&str]) -> i64 {
        let mut c = LineCount::default();
        for p in parts {
            c.feed(p.as_bytes());
        }
        c.rows()
    }

    #[test]
    fn records_are_counted_without_the_header_across_chunks() {
        assert_eq!(
            rows(&["address,amount
0xa,1
0xb,2
"]),
            2
        );
        assert_eq!(
            rows(&["0xa,1
0xb,2"]),
            2,
            "no final newline"
        );
        assert_eq!(
            rows(&[
                "0x", "a,1
", "
0xb", ",2
"
            ]),
            2,
            "chunks, CRLF, blank lines"
        );
        assert_eq!(rows(&[""]), 0);
    }
}
