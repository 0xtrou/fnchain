//! Chain-agnostic domain logic (ADR-019, ADR-027): visual APIs and document APIs.
//! Each module declares its APIs with `Api::builder`; `engine()` registers them.

pub mod chart;
pub mod docs;
pub mod errors;
pub mod flow;
pub mod num;
pub mod opts;
pub mod pnl;
pub use fnchain_shared_render::time;

use fnchain_shared_engine::Engine;

/// Every util API version this domain serves.
pub fn engine() -> Engine {
    Engine::builder("util")
        .api(chart::render_v1())
        .api(pnl::card_v1())
        .api(flow::render_v1())
        .api(docs::invoice::render_v1())
        .api(docs::receipt::render_v1())
        .api(docs::statement::render_v1())
        .build()
}

#[cfg(test)]
mod tests {
    use fnchain_shared_engine::verify_vectors;

    #[test]
    fn engine_builds_and_vectors_hold() {
        let e = super::engine();
        assert!(e.apis().count() >= 1, "an API failed to register");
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
