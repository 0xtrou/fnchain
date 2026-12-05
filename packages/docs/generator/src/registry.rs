//! Every source the generator reads. Adding a domain crate means adding it here;
//! the generator fails if two crates declare the same error code or a spec
//! names an API that is not in the catalog.

use gbx_shared_core::ErrorDef;
use gbx_shared_core::spec::ApiSpec;

/// Error registries by owner (the domain that raises them).
pub fn error_registries() -> Vec<(&'static str, &'static [&'static ErrorDef])> {
    vec![
        ("platform", gbx_shared_core::codes::ALL),
        ("identity", gbx_identity_core::errors::ALL),
    ]
}

/// Live API specs from every domain core.
pub fn api_specs() -> Vec<ApiSpec> {
    Vec::new()
}
