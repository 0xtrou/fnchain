//! Jobs domain logic (ADR-007, ADR-014). The Worker is in `workers/jobs`.

pub mod errors;
pub mod flow;
pub mod model;

pub const DOMAIN: &str = "jobs";
