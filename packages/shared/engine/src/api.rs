//! `ApiBuilder`: the one way to declare an API version (ADR-027).
//!
//! ```ignore
//! Api::builder::<ConvertIn, ConvertOut>("evm.units.convert", "1.0.0")
//!     .summary("Convert between wei, gwei and ether")
//!     .description("Exact decimal conversion of token amounts.")
//!     .errors(&[&errors::INVALID_AMOUNT])
//!     .vectors(include_str!("../../vectors/units.convert.v1.json"))
//!     .handler(convert)
//! ```

use crate::ctx::Ctx;
use crate::job::{JobHooks, JobIo, JobPlan, MemIo};
use fnchain_shared_core::spec::{ApiSpec, Example, parse_semver, schema_of};
use fnchain_shared_core::{ApiError, ErrorDef, codes};
use futures::future::LocalBoxFuture;
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::future::Future;
use std::marker::PhantomData;
use std::rc::Rc;

pub(crate) type Erased =
    Box<dyn Fn(Value, Ctx) -> LocalBoxFuture<'static, Result<Value, ApiError>>>;

/// A built API version: contract, docs and handler together.
pub struct Api {
    pub id: &'static str,
    /// `MAJOR.MINOR.PATCH`.
    pub version: &'static str,
    pub major: u32,
    pub summary: &'static str,
    pub description: &'static str,
    pub errors: Vec<&'static ErrorDef>,
    pub(crate) vectors: &'static str,
    pub(crate) schemas: fn() -> (Value, Value),
    pub(crate) handler: Erased,
    pub(crate) job: Option<JobHooks>,
}

impl std::fmt::Debug for Api {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.tag())
    }
}

impl Api {
    pub fn builder<I, O>(id: &'static str, version: &'static str) -> ApiBuilder<I, O> {
        ApiBuilder {
            id,
            version,
            summary: "",
            description: "",
            errors: Vec::new(),
            vectors: "[]",
            _io: PhantomData,
        }
    }

    /// `evm.units.convert@1.2.0`, as sent in `X-Api-Version`.
    pub fn tag(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }

    /// Golden vectors: `[{ name, input, output | error, rpc? }]`.
    pub fn examples(&self) -> Vec<Value> {
        match serde_json::from_str(self.vectors) {
            Ok(Value::Array(v)) => v,
            _ => Vec::new(),
        }
    }

    /// The documented contract. Schemas are generated here, not at build time,
    /// so a Worker that only dispatches never pays for them.
    pub fn spec(&self) -> ApiSpec {
        let (input_schema, output_schema) = (self.schemas)();
        let examples = self
            .examples()
            .into_iter()
            .filter(|v| v.get("output").is_some())
            .map(|v| Example {
                name: v
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("example")
                    .to_string(),
                input: v.get("input").cloned().unwrap_or(Value::Null),
                output: v.get("output").cloned().unwrap_or(Value::Null),
            })
            .collect();
        ApiSpec {
            id: self.id,
            version: self.version,
            summary: self.summary,
            description: self.description,
            input_schema,
            output_schema,
            examples,
            errors: self.errors.clone(),
        }
    }

    /// A job API runs in the queue consumer (`runtime: queue-r2`).
    pub fn is_job(&self) -> bool {
        self.job.is_some()
    }

    /// Check a job's input without running it: its shape and size limits.
    pub fn job_validate(&self, input: &Value) -> Result<JobPlan, ApiError> {
        match &self.job {
            Some(j) => (j.validate)(input),
            None => Err(ApiError::of(&codes::API_NOT_AVAILABLE)),
        }
    }

    /// Run a job with the given I/O: validate, then run. The answer is the summary.
    pub async fn job_run(
        &self,
        input: Value,
        ctx: Ctx,
        io: Rc<dyn JobIo>,
    ) -> Result<Value, ApiError> {
        match &self.job {
            Some(j) => {
                (j.validate)(&input)?;
                (j.run)(input, ctx, io).await
            }
            None => Err(ApiError::of(&codes::API_NOT_AVAILABLE)),
        }
    }

    /// Decode, run, encode. Input that does not match the type is `invalid_input`.
    pub async fn call(&self, input: Value, ctx: Ctx) -> Result<Value, ApiError> {
        (self.handler)(input, ctx).await
    }
}

/// Typed builder; `I` and `O` fix the schemas and the handler signature.
pub struct ApiBuilder<I, O> {
    id: &'static str,
    version: &'static str,
    summary: &'static str,
    description: &'static str,
    errors: Vec<&'static ErrorDef>,
    vectors: &'static str,
    _io: PhantomData<fn(I) -> O>,
}

fn decode<I: DeserializeOwned>(input: Value) -> Result<I, ApiError> {
    serde_json::from_value(input).map_err(|e| ApiError::new(&codes::INVALID_INPUT, e.to_string()))
}

fn encode<O: Serialize>(out: O) -> Result<Value, ApiError> {
    serde_json::to_value(out).map_err(|e| ApiError::internal(format!("encode output: {e}")))
}

impl<I, O> ApiBuilder<I, O>
where
    I: DeserializeOwned + JsonSchema + 'static,
    O: Serialize + JsonSchema + 'static,
{
    /// One line, sentence case, no period.
    pub fn summary(mut self, s: &'static str) -> Self {
        self.summary = s;
        self
    }
    pub fn description(mut self, s: &'static str) -> Self {
        self.description = s;
        self
    }
    /// Domain errors this API can return (platform codes apply to all).
    pub fn errors(mut self, e: &[&'static ErrorDef]) -> Self {
        self.errors.extend_from_slice(e);
        self
    }
    /// Golden vectors as JSON (usually `include_str!`).
    pub fn vectors(mut self, json: &'static str) -> Self {
        self.vectors = json;
        self
    }

    /// A pure handler: no I/O.
    pub fn handler(self, f: fn(I) -> Result<O, ApiError>) -> Api {
        self.finish(Box::new(move |input, _ctx| {
            let out = decode::<I>(input).and_then(f).and_then(encode);
            Box::pin(async move { out })
        }))
    }

    /// A handler that reads chain state through `Ctx::rpc`.
    pub fn handler_async<F, Fut>(self, f: F) -> Api
    where
        F: Fn(I, Ctx) -> Fut + 'static,
        Fut: Future<Output = Result<O, ApiError>> + 'static,
    {
        self.finish(Box::new(move |input, ctx| match decode::<I>(input) {
            Ok(i) => {
                let fut = f(i, ctx);
                Box::pin(async move { fut.await.and_then(encode) })
            }
            Err(e) => Box::pin(async move { Err(e) }),
        }))
    }

    /// A job API: `validate` runs at submit time, `run` in the queue consumer.
    /// The synchronous handler (golden vectors, docs examples) runs the same
    /// code against in-memory I/O and answers with the summary.
    pub fn job<F, Fut>(self, validate: fn(&I) -> Result<JobPlan, ApiError>, run: F) -> Api
    where
        F: Fn(I, Ctx, Rc<dyn JobIo>) -> Fut + 'static,
        Fut: Future<Output = Result<O, ApiError>> + 'static,
    {
        let run = Rc::new(run);
        let for_handler = run.clone();
        let mut api = self.finish(Box::new(move |input, ctx| match decode::<I>(input) {
            Ok(i) => match validate(&i) {
                Ok(_) => {
                    let fut = for_handler(i, ctx, Rc::new(MemIo::new()));
                    Box::pin(async move { fut.await.and_then(encode) })
                }
                Err(e) => Box::pin(async move { Err(e) }),
            },
            Err(e) => Box::pin(async move { Err(e) }),
        }));
        api.job = Some(JobHooks {
            validate: Box::new(move |v| validate(&decode::<I>(v.clone())?)),
            run: Box::new(move |input, ctx, io| match decode::<I>(input) {
                Ok(i) => {
                    let fut = run(i, ctx, io);
                    Box::pin(async move { fut.await.and_then(encode) })
                }
                Err(e) => Box::pin(async move { Err(e) }),
            }),
        });
        api
    }

    fn finish(self, handler: Erased) -> Api {
        Api {
            id: self.id,
            version: self.version,
            major: parse_semver(self.version).map_or(0, |(m, _, _)| m as u32),
            summary: self.summary,
            description: self.description,
            errors: self.errors,
            vectors: self.vectors,
            schemas: || (schema_of::<I>(), schema_of::<O>()),
            handler,
            job: None,
        }
    }
}
