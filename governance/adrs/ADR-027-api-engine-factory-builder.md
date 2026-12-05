# ADR-027 · API engine: every API is built with a builder and served by one engine

- Status: Accepted
- Date: 2026-12-05

## Context
On 2026-12-05 the founder asked for APIs to be built with a factory/builder abstraction, "like an engine" ([DEC-030](../decisions/DEC-030-api-engine.md)).

Without it, each domain would write its own dispatch, input decoding, version checks, vector tests and spec list. Five chains plus `util` would mean six copies of the same plumbing, drifting apart. ADR-020 (docs from code) and ADR-025 (versions as products) both need one place that knows every API version.

## Decision
1. **New crate `gbx-shared-engine`** (`packages/shared/engine`). No business logic, no `worker` dependency, tested with `cargo test`.
2. **One way to declare an API version: `ApiBuilder`.**
   ```rust
   Api::builder::<ConvertIn, ConvertOut>("evm.units.convert", "1.0.0")
       .summary("Convert between wei, gwei and ether")
       .description("…")
       .errors(&[&errors::INVALID_AMOUNT])
       .vectors(include_str!("../../vectors/evm.units.convert.v1.json"))
       .handler(convert)            // pure: fn(I) -> Result<O, ApiError>
       // or .handler_async(f)      // reads chain state via Ctx::rpc
   ```
   - The input and output types give the schemas; nothing is written twice.
   - Input that does not decode is `invalid_input`.
3. **One engine per domain.** Each domain core exposes `pub fn engine() -> Engine`, built with `Engine::builder("<domain>").api(..).build()`. Building checks:
   - ids are `<chain>.<area>.<action>`;
   - versions are `MAJOR.MINOR.PATCH` with major ≥ 1;
   - no (id, major) twice; at most three majors per id (ADR-025);
   - every version has a summary.
4. **The engine is used three ways, so they cannot disagree:**
   - **Workers:** a domain Worker is one call, `gbx_shared_edge::serve::serve(&engine(), req, env)`. It answers `/health` and signed `POST /internal/call` from the gateway (`X-Gbx-Api-Id`, `X-Gbx-Api-Version` = the major), and returns `X-Api-Version: id@semver`.
   - **Tests:** each domain has one test that calls `verify_vectors(&engine())`. Every API version must have golden vectors (FR-API-4); a vector holds `output` or an expected `error` code, and `rpc` with recorded node answers for async APIs. A node call that was not recorded fails.
   - **Docs:** `gbx-docs` lists every engine in `registry.rs`. It checks each engine against the catalog (version exists and is not sunset, right domain), checks every released catalog version has code, runs the vectors, writes the per-version reference and updates `packages/docs/versions.lock.json`.
5. **Handlers reach the outside only through `Ctx`.** For now that is `Ctx::rpc(network, method, params)`. A Worker fills it with node URLs from `RPC_<NETWORK>` secrets (`evm:1` → `RPC_EVM_1`). Vectors fill it with recorded answers. A handler never touches `worker`, `Env` or `fetch`.
6. `ApiSpec` stays as the documented contract, but only the engine builds it.

## Consequences
- Adding an API is: types, a handler, vectors, one `.api(..)` line, one catalog `versions` entry. Routing, decoding, versions, tests and docs come with it.
- A new chain is a new `engine()` plus a one-line Worker.
- Billing, metering, keys and feedback URLs stay in the gateway: an engine only computes.
- The shared crates grow by one: `shared/` holds core types, edge helpers and the engine, still no business logic (ADR-019).
