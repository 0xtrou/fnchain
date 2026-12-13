//! EVM domain logic (ADR-019, ADR-027): pure functional APIs on the API engine.
//! Each module declares its APIs with `Api::builder`; `engine()` registers them.

#[cfg(target_arch = "wasm32")]
mod no_random {
    fn refuse(_buf: &mut [u8]) -> Result<(), getrandom_02::Error> {
        Err(getrandom_02::Error::UNSUPPORTED)
    }
    getrandom_02::register_custom_getrandom!(refuse);
}

pub mod abi;
pub mod amm;
pub mod batch;
pub mod bls;
pub mod calldata;
pub mod codec;
pub mod diagram;
pub mod errors;
pub mod fee;
pub mod hook;
pub mod jsonabi;
pub mod liquidation;
pub mod logs;
pub mod lp;
pub mod lp_optimize;
pub mod merkle;
pub mod mpt;
pub mod natspec;
pub mod node;
pub mod openapi;
pub mod proof;
pub mod route;
pub mod sdk;
pub mod sig;
pub mod sol;
pub mod storage;
pub mod tx;
pub mod units;
pub mod userop;
pub mod util;
pub mod vm;
pub mod vm_run;
// evm container APIs (compile, decompile, source.verify, storage.diff)
pub mod bytecode;
pub mod compile;
pub mod decompile;
pub mod flow;
pub mod source_verify;
pub mod storage_diff;
pub mod toolchain;

use fnchain_shared_engine::Engine;

/// Every EVM API version this domain serves.
pub fn engine() -> Engine {
    Engine::builder("evm")
        .api(tx::decode_v1())
        .api(calldata::encode_v1())
        .api(codec::rlp_v1())
        .api(sig::verify_v1())
        .api(storage::slot_v1())
        .api(batch::batch_v1())
        .api(amm::quote_v1())
        .api(liquidation::price_v1())
        .api(hook::salt_v1())
        // evm RPC APIs (fee.l2, proof.verify, abi.openapi, aa.userop)
        .api(fee::l2_v1())
        .api(proof::verify_v1())
        .api(openapi::openapi_v1())
        .api(userop::userop_v1())
        // evm pure APIs (vm, bls, route, diagram, sdk, natspec)
        .api(vm::execute_v1())
        .api(bls::aggregate_v1())
        .api(route::split_v1())
        .api(diagram::diagram_v1())
        .api(sdk::sdk_v1())
        .api(natspec::docs_v1())
        // evm container APIs (compile, decompile, source.verify, storage.diff)
        .api(compile::compile_v1())
        .api(decompile::decompile_v1())
        .api(source_verify::verify_v1())
        .api(storage_diff::diff_v1())
        .api(merkle::distribution_v1())
        .api(lp::backtest_v1())
        .api(lp_optimize::optimize_v1())
        .api(logs::export_v1())
        .build()
}

#[cfg(test)]
mod tests {
    use fnchain_shared_engine::verify_vectors;

    #[test]
    fn engine_builds_and_vectors_hold() {
        let e = super::engine();
        assert_eq!(e.apis().count(), 27, "an API failed to register");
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
