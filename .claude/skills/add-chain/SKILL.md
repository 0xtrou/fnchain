---
name: add-chain
description: Add support for a new blockchain (crate, Worker, RPC config, catalog entries). Use when asked to support a chain that has no crates/<chain> yet.
---

# Add a chain

Layout follows [ADR-0009](../../../docs/decisions/0009-monorepo-layout-chain-modules.md).

1. **Decide the minimum set**: address convert, signature verify, tx build, tx decode. These four make a chain usable. Add them to `docs/catalog/apis.json` with the `catalog-update` skill (`chain` value must be added to the allowed set in `scripts/build-catalog.ts`).
2. **Crate** `crates/<chain>`: pure logic, `wasm32-unknown-unknown` compatible. Pick libraries that build for WASM without a native runtime; record the choice in `memory/learnings.md`.
3. **Worker** `workers/chain-<chain>`: `workers-rs` adapter with a `wrangler.toml`, bound from the gateway with a service binding. Keep the WASM size within the per-Worker budget (1 s startup limit).
4. **RPC**: add at least two providers to `crates/rpc` config for the chain, with health checks.
5. **Gateway routing**: map `/v1/<chain>/*` to the new binding.
6. **Tests**: golden vectors for each API (see `add-api`).
7. **Docs**: regenerate the catalog (`pnpm catalog:build`), add a guide page in the Next.js docs.
8. **ADR** if the chain needs anything unusual (custom runtime, container-only tooling).
