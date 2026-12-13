---
name: add-chain
description: Add support for a new blockchain (crate, Worker, RPC config, catalog entries). Use when asked to support a chain that has no packages/<chain>/core yet.
---

# Add a chain

Layout follows [ADR-009](../../../governance/adrs/ADR-009-monorepo-layout-chain-modules.md) (one crate and one Worker per chain) and [ADR-018](../../../governance/adrs/ADR-018-repo-layout-mirrors-gumpbox-hq.md) (folders).

1. **Decide the minimum set**: address convert, signature verify, tx build, tx decode. These four make a chain usable. Add them to `packages/catalog/apis.json` with the `catalog-update` skill (`chain` value must be added to the allowed set in `packages/catalog/scripts/build.ts`).
2. **Crate** `packages/<chain>/core`: pure logic, `wasm32-unknown-unknown` compatible. Pick libraries that build for WASM without a native runtime; record the choice as a new MEM note in `governance/memory/`.
3. **Worker** `packages/<chain>/workers/chain-<chain>`: `workers-rs` adapter with a `wrangler.toml`, bound from the gateway with a service binding. Keep the WASM size within the per-Worker budget (1 s startup limit).
3b. **Domain README** `packages/<chain>/README.md`: the APIs, the Worker `fnchain-<chain>-chain-<chain>`, containers, RPC providers, and how to debug it ([ADR-019](../../../governance/adrs/ADR-019-packages-by-domain.md)).
3c. **Contracts** ([ADR-051](../../../governance/adrs/ADR-051-contracts-abis-and-idls-in-packages-contracts.md)): a program, contract or IDL the chain's APIs use goes in `packages/contracts/<chain>/<id>/` (`idl.json` or `abi.json` from an authoritative source, `meta.json` with the id or address per network, `source_url`, `licence`). Teach `packages/contracts/scripts/build.ts` and, when Rust reads it, `packages/contracts/core/build.rs` the new `<chain>/` folder, then run `bun run contracts:build`.
4. **RPC**: add at least two providers to `packages/shared/rpc` config for the chain, with health checks.
5. **Gateway routing**: map `/v1/<chain>/*` to the new binding.
6. **Tests**: golden vectors for each API (see `add-api`).
7. **Docs**: regenerate the catalog (`bun run catalog:build`), add a guide page in the Next.js docs.
8. **ADR** if the chain needs anything unusual (custom runtime, container-only tooling).
