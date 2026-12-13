//! Solana domain logic (ADR-019, ADR-027). Each module declares its APIs with
//! `Api::builder`; `engine()` registers them.

pub mod errors;
pub mod launch;

use fnchain_shared_engine::Engine;

/// Every Solana API version this domain serves.
pub fn engine() -> Engine {
    Engine::builder("solana").api(launch::card_v1()).build()
}

#[cfg(test)]
mod tests {
    use fnchain_shared_engine::verify_vectors;

    #[test]
    fn engine_builds_and_vectors_hold() {
        let e = super::engine();
        assert_eq!(e.apis().count(), 1, "an API failed to register");
        let failures = verify_vectors(&e);
        assert!(
            failures.is_empty(),
            "{}",
            failures
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    #[test]
    fn engine_matches_the_catalog() {
        let problems = super::engine().check_catalog(fnchain_shared_core::catalog::Catalog::get());
        assert!(problems.is_empty(), "{problems:?}");
    }
}
