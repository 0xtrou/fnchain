//! Gateway logic. Pure: time, randomness and I/O are passed in, so the whole
//! request lifecycle (phase-0-technical-design §3, internal-contracts §3 to §6)
//! is tested with plain `cargo test`. The Worker only moves bytes.

pub mod account;
pub mod auth;
pub mod cors;
pub mod event;
pub mod meta;
pub mod plan;

pub use account::{
    CommitReply, CommitRequest, ReleaseRequest, ReserveReply, ReserveRequest, Settle,
};
pub use auth::{KeyInfo, NegativeCache};
pub use meta::ResponseMeta;
pub use plan::{CallPlan, JOB_HOLD_MS, JOBS_BINDING};

/// Domain name used in logs and the Worker name (`snapfzz-gateway-gateway`).
pub const DOMAIN: &str = "gateway";

/// How long a domain Worker may take before the call counts as failed.
pub const UPSTREAM_TIMEOUT_MS: u64 = 30_000;
