//! What a handler may use besides its input. Handlers stay pure: the only way
//! out is the `Rpc` port, which the Worker fills with a real node client and
//! the golden-vector runner fills with recorded answers.

use futures::future::LocalBoxFuture;
use serde_json::Value;
use snapfzz_shared_core::{ApiError, codes};
use std::rc::Rc;

/// JSON-RPC to a chain node. `network` is the catalog chain or a named network
/// (`evm:1`, `solana:mainnet`).
pub trait Rpc {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>>;
}

/// The context passed to every handler call. Cheap to clone.
#[derive(Clone)]
pub struct Ctx {
    pub request_id: String,
    /// The account has the `white_label_cards` perk: rendered images carry no
    /// Snapfzz branding. Set by the gateway; false everywhere else.
    pub white_label: bool,
    rpc: Rc<dyn Rpc>,
}

impl Ctx {
    pub fn new(request_id: impl Into<String>, rpc: Rc<dyn Rpc>) -> Self {
        Ctx {
            request_id: request_id.into(),
            white_label: false,
            rpc,
        }
    }
    pub fn with_white_label(mut self, on: bool) -> Self {
        self.white_label = on;
        self
    }
    /// A context with no node access, for pure APIs and tests.
    pub fn pure() -> Self {
        Ctx::new("req_test", Rc::new(NoRpc))
    }
    pub async fn rpc(&self, network: &str, method: &str, params: Value) -> Result<Value, ApiError> {
        self.rpc.call(network.into(), method.into(), params).await
    }
}

/// Refuses every call: an API that reaches it was declared pure by mistake.
pub struct NoRpc;

impl Rpc for NoRpc {
    fn call(
        &self,
        _: String,
        method: String,
        _: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        Box::pin(async move {
            Err(ApiError::internal(format!(
                "no RPC in this context ({method})"
            )))
        })
    }
}

/// Answers from a golden vector's `rpc` list: `[{ network, method, params, result | error }]`.
/// A call that was not recorded fails, so vectors pin every node call an API makes.
pub struct Recorded(pub Vec<Value>);

impl Rpc for Recorded {
    fn call(
        &self,
        network: String,
        method: String,
        params: Value,
    ) -> LocalBoxFuture<'static, Result<Value, ApiError>> {
        let hit = self.0.iter().find(|r| {
            r.get("method").and_then(Value::as_str) == Some(method.as_str())
                && r.get("network")
                    .and_then(Value::as_str)
                    .is_none_or(|n| n == network)
                && r.get("params").is_none_or(|p| *p == params)
        });
        let out = match hit {
            Some(r) => match r.get("error") {
                Some(e) => Err(ApiError::new(&codes::UPSTREAM_UNAVAILABLE, e.to_string())),
                None => Ok(r.get("result").cloned().unwrap_or(Value::Null)),
            },
            None => Err(ApiError::internal(format!(
                "unrecorded RPC call {network} {method} {params}"
            ))),
        };
        Box::pin(async move { out })
    }
}
