//! Every source the generator reads. Adding a domain means adding its error
//! registry and its `engine()` here; the generator fails if two crates declare
//! the same error code or an engine disagrees with the catalog.

use gbx_shared_core::ErrorDef;
use gbx_shared_engine::Engine;

/// Error registries by owner (the domain that raises them).
pub fn error_registries() -> Vec<(&'static str, &'static [&'static ErrorDef])> {
    vec![
        ("platform", gbx_shared_core::codes::ALL),
        ("identity", gbx_identity_core::errors::ALL),
        ("billing", gbx_billing_core::errors::ALL),
        ("usage", gbx_usage_core::errors::ALL),
        ("agents", gbx_agents_core::errors::ALL),
        ("evm", gbx_evm_core::errors::ALL),
        ("feedback", gbx_feedback_core::errors::ALL),
    ]
}

/// One API engine per API domain (ADR-027).
pub fn engines() -> Vec<Result<Engine, String>> {
    vec![Ok(gbx_evm_core::engine())]
}
