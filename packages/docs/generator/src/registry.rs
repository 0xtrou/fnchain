//! Every source the generator reads. Adding a domain means adding its error
//! registry and its `engine()` here; the generator fails if two crates declare
//! the same error code or an engine disagrees with the catalog.

use fnchain_shared_core::ErrorDef;
use fnchain_shared_engine::Engine;

/// Error registries by owner (the domain that raises them).
pub fn error_registries() -> Vec<(&'static str, &'static [&'static ErrorDef])> {
    vec![
        ("platform", fnchain_shared_core::codes::ALL),
        ("identity", fnchain_identity_core::errors::ALL),
        ("billing", fnchain_billing_core::errors::ALL),
        ("usage", fnchain_usage_core::errors::ALL),
        ("agents", fnchain_agents_core::errors::ALL),
        ("evm", fnchain_evm_core::errors::ALL),
        ("util", fnchain_util_core::errors::ALL),
        ("solana", fnchain_solana_core::errors::ALL),
        ("feedback", fnchain_feedback_core::errors::ALL),
        ("jobs", fnchain_jobs_core::errors::ALL),
        ("security", fnchain_security_core::errors::ALL),
    ]
}

/// One API engine per API domain (ADR-027).
pub fn engines() -> Vec<Result<Engine, String>> {
    vec![
        Ok(fnchain_evm_core::engine()),
        Ok(fnchain_util_core::engine()),
        Ok(fnchain_solana_core::engine()),
    ]
}
