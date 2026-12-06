//! Every source the generator reads. Adding a domain means adding its error
//! registry and its `engine()` here; the generator fails if two crates declare
//! the same error code or an engine disagrees with the catalog.

use snapfzz_shared_core::ErrorDef;
use snapfzz_shared_engine::Engine;

/// Error registries by owner (the domain that raises them).
pub fn error_registries() -> Vec<(&'static str, &'static [&'static ErrorDef])> {
    vec![
        ("platform", snapfzz_shared_core::codes::ALL),
        ("identity", snapfzz_identity_core::errors::ALL),
        ("billing", snapfzz_billing_core::errors::ALL),
        ("usage", snapfzz_usage_core::errors::ALL),
        ("agents", snapfzz_agents_core::errors::ALL),
        ("evm", snapfzz_evm_core::errors::ALL),
        ("util", snapfzz_util_core::errors::ALL),
        ("solana", snapfzz_solana_core::errors::ALL),
        ("feedback", snapfzz_feedback_core::errors::ALL),
        ("jobs", snapfzz_jobs_core::errors::ALL),
        ("security", snapfzz_security_core::errors::ALL),
    ]
}

/// One API engine per API domain (ADR-027).
pub fn engines() -> Vec<Result<Engine, String>> {
    vec![
        Ok(snapfzz_evm_core::engine()),
        Ok(snapfzz_util_core::engine()),
        Ok(snapfzz_solana_core::engine()),
    ]
}
