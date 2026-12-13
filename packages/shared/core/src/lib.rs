//! Core types shared by every Fnchain Worker. No business logic and no
//! dependency on the `worker` crate (ADR-019), so everything here is tested
//! with plain `cargo test`.

pub mod catalog;
pub mod credits;
pub mod enginewire;
pub mod error;
pub mod event;
pub mod exchange;
pub mod feedback;
pub mod hostsig;
pub mod ids;
pub mod internal;
pub mod networks;
pub mod pricing;
pub mod ratelimit;
pub mod runtime;
pub mod secrets;
pub mod spec;
pub mod time;

pub use error::{ApiError, ApiResult, ErrorDef, ErrorType, codes};

/// Platform version. Comes from the workspace `Cargo.toml`, so every Worker,
/// generated document and response header carries the same number.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Major version in the public path (`/v1`).
pub const API_PATH_VERSION: &str = "v1";
