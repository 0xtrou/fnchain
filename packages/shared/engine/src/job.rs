//! Job APIs (`queue-r2` runtime, ADR-007). A job API is an ordinary API in the
//! engine with one more part: `validate` (cheap, no I/O, at submit time) and
//! `run` (in the queue consumer). `run` talks to the outside only through
//! [`JobIo`] (uploaded inputs, the result file, progress) and `Ctx::rpc`, so the
//! golden-vector runner can run the very same code against [`MemIo`].

use fnchain_shared_core::ApiError;
use futures::future::LocalBoxFuture;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What `validate` learns about a job without running it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobPlan {
    /// Size of the job in the unit of the API (rows, blocks). Monthly free runs
    /// are only used for jobs up to their `max_rows`.
    pub units: i64,
    /// Uploads the job reads. The Worker checks they exist and belong to the account.
    pub uploads: Vec<String>,
}

/// An uploaded input, read in chunks.
pub trait Chunks {
    fn next(&mut self) -> LocalBoxFuture<'_, Result<Option<Vec<u8>>, ApiError>>;
}

/// The result file, written in order. Only one per job.
pub trait Output {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> LocalBoxFuture<'a, Result<(), ApiError>>;
    /// Close the file. `rows` is the number of records in it.
    fn finish(self: Box<Self>, rows: u64) -> LocalBoxFuture<'static, Result<(), ApiError>>;
}

/// The job's way out. `'static` futures so a handler can hold it across awaits.
pub trait JobIo {
    fn open_upload(&self, id: &str) -> LocalBoxFuture<'static, Result<Box<dyn Chunks>, ApiError>>;
    fn create_output(
        &self,
        content_type: &str,
        ext: &str,
    ) -> LocalBoxFuture<'static, Result<Box<dyn Output>, ApiError>>;
    /// Progress 0 to 100. Best effort: a failure here never fails the job.
    fn progress(&self, percent: u8) -> LocalBoxFuture<'static, ()>;
}

pub(crate) type Validate = Box<dyn Fn(&Value) -> Result<JobPlan, ApiError>>;
pub(crate) type Run = Box<
    dyn Fn(Value, crate::Ctx, Rc<dyn JobIo>) -> LocalBoxFuture<'static, Result<Value, ApiError>>,
>;

pub(crate) struct JobHooks {
    pub validate: Validate,
    pub run: Run,
}

/// A result file held in memory, as [`MemIo`] collected it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemFile {
    pub content_type: String,
    pub ext: String,
    pub bytes: Vec<u8>,
    pub rows: u64,
}

/// In-memory [`JobIo`] for golden vectors and tests. Uploads are served in
/// chunks of `chunk` bytes so that code which splits records across chunks is
/// exercised.
#[derive(Clone)]
pub struct MemIo {
    uploads: Rc<BTreeMap<String, Vec<u8>>>,
    chunk: usize,
    file: Rc<RefCell<Option<MemFile>>>,
    progress: Rc<RefCell<Vec<u8>>>,
}

impl MemIo {
    pub fn new() -> Self {
        Self::with_uploads(BTreeMap::new(), 4096)
    }
    pub fn with_uploads(uploads: BTreeMap<String, Vec<u8>>, chunk: usize) -> Self {
        MemIo {
            uploads: Rc::new(uploads),
            chunk: chunk.max(1),
            file: Rc::default(),
            progress: Rc::default(),
        }
    }
    /// The finished result file, if the job wrote one.
    pub fn file(&self) -> Option<MemFile> {
        self.file.borrow().clone()
    }
    pub fn progress_log(&self) -> Vec<u8> {
        self.progress.borrow().clone()
    }
}

impl Default for MemIo {
    fn default() -> Self {
        Self::new()
    }
}

struct MemChunks {
    data: Vec<u8>,
    at: usize,
    chunk: usize,
}

impl Chunks for MemChunks {
    fn next(&mut self) -> LocalBoxFuture<'_, Result<Option<Vec<u8>>, ApiError>> {
        let out = if self.at >= self.data.len() {
            None
        } else {
            let end = (self.at + self.chunk).min(self.data.len());
            let part = self.data[self.at..end].to_vec();
            self.at = end;
            Some(part)
        };
        Box::pin(async move { Ok(out) })
    }
}

struct MemOutput {
    content_type: String,
    ext: String,
    bytes: Vec<u8>,
    sink: Rc<RefCell<Option<MemFile>>>,
}

impl Output for MemOutput {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> LocalBoxFuture<'a, Result<(), ApiError>> {
        self.bytes.extend_from_slice(bytes);
        Box::pin(async { Ok(()) })
    }
    fn finish(self: Box<Self>, rows: u64) -> LocalBoxFuture<'static, Result<(), ApiError>> {
        *self.sink.borrow_mut() = Some(MemFile {
            content_type: self.content_type,
            ext: self.ext,
            bytes: self.bytes,
            rows,
        });
        Box::pin(async { Ok(()) })
    }
}

impl JobIo for MemIo {
    fn open_upload(&self, id: &str) -> LocalBoxFuture<'static, Result<Box<dyn Chunks>, ApiError>> {
        let found = self.uploads.get(id).cloned();
        let chunk = self.chunk;
        let id = id.to_string();
        Box::pin(async move {
            match found {
                Some(data) => Ok(Box::new(MemChunks { data, at: 0, chunk }) as Box<dyn Chunks>),
                None => Err(ApiError::invalid(
                    "upload_id",
                    format!("Upload {id} was not found."),
                )),
            }
        })
    }
    fn create_output(
        &self,
        content_type: &str,
        ext: &str,
    ) -> LocalBoxFuture<'static, Result<Box<dyn Output>, ApiError>> {
        let out = MemOutput {
            content_type: content_type.into(),
            ext: ext.into(),
            bytes: Vec::new(),
            sink: self.file.clone(),
        };
        Box::pin(async move { Ok(Box::new(out) as Box<dyn Output>) })
    }
    fn progress(&self, percent: u8) -> LocalBoxFuture<'static, ()> {
        self.progress.borrow_mut().push(percent);
        Box::pin(async {})
    }
}
