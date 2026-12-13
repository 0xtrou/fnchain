---
name: add-api
description: Implement one API from the catalog end to end (Rust types, logic, Worker route, golden vectors, metering, docs). Use when asked to build, implement or ship an API listed in packages/catalog/apis.json.
---

# Add an API

Every API is a pure function: input → output ([ADR-001](../../../governance/adrs/ADR-001-functional-apis-only.md)). Our code is Rust ([ADR-005](../../../governance/adrs/ADR-005-stack-rust-backend-nextjs-frontend.md)).

## 1. Find it in the catalog
- Look up the entry in `packages/catalog/apis.json` by `id` (e.g. `solana.tx.decode`). Note `endpoint`, `chain`, `credit_tier`, `runtime`, `dependencies`.
- Not in the catalog? Add it first with the `catalog-update` skill. Never ship an API that is not in the catalog.

## Brand and hosts
- An image or document API draws the Fnchain mark with `brand::mark` and the accent `brand::ACCENT` from `fnchain_shared_render::brand`, and prints the use notice (ADR-043). Never draw another brand's mark.
- No host names in code, docs or examples: paths are relative (`/v1/...`, `/docs/...`), tests use `localhost` or `127.0.0.1`, and a deployment's hosts live only in its own deploy config (ADR-054). Never `example.com`.
- With billing off (the default) a call is unmetered; the catalog `credit_tier` still drives pricing when billing is on.

## 2. Define the types (packages/<chain>/core)
- Request and response structs in `packages/<chain>/core/src/<area>/types.rs` with `serde::{Serialize, Deserialize}` and `schemars::JsonSchema`. Use `#[serde(deny_unknown_fields)]` on requests.
- Amounts as strings of integers in the smallest unit (wei, lamports, nanoton, MIST, sats) plus a decimal string for display. Never floats for money.
- Add a short `summary: Option<String>` to responses where it helps an agent.

## 3. Write the logic (pure)
- `packages/<chain>/core` has no network, clock or randomness. Inputs it needs from the chain (pool state, ALTs, IDL) are function parameters.
- Must compile for `wasm32-unknown-unknown` when the runtime is `worker`: `cargo build -p <crate> --target wasm32-unknown-unknown`.
- Reject key-like inputs (`forbidden_secret`) — see [ADR-006](../../../governance/adrs/ADR-006-non-custodial-no-private-keys.md).
- Contracts, ABIs and IDLs live in `packages/contracts` ([ADR-051](../../../governance/adrs/ADR-051-contracts-abis-and-idls-in-packages-contracts.md)), never as literals in the domain. Calling a contract the package does not have: add `evm/<id>/abi.json` copied from an authoritative source (the project's npm package, its verified source compiled with the pinned compiler, or its ABI snapshot at a tag) and `meta.json` (addresses by chain id, `source_url`, `licence`, `used_by`), run `bun run contracts:build`, then use the generated constant (`fnchain_contracts::evm::<ID>`; `abi::contract_function` gives an `alloy_json_abi::Function`). A Solana program goes in `solana/<program>/idl.json` with the program id per cluster in `meta.json`. Test-only contracts go in `evm/fixtures/contracts`. Never write an ABI by hand.

## 4. Golden vectors first
- Put fixtures in `packages/<chain>/vectors/<api-id>.v<major>.json` (ADR-019): `[{ "name", "input", "output" | "error", "rpc"?, "source" }]`. `error` is the expected code; `rpc` lists recorded node answers `{ network, method, params, result }` for APIs that read chain state. Source = spec, reference implementation or on-chain tx/account with its hash.
- The domain's single `verify_vectors(&engine())` test runs them (ADR-027); write the vectors before the implementation. Add property tests (`proptest`) for math: AMM, fees, Merkle.
- Quotes must match on-chain results to the smallest unit (NFR-COR-2).

## 5. Register it in the engine (ADR-027)
- Build the version with `Api::builder::<In, Out>("<id>", "1.0.0").summary(..).description(..).errors(&[..]).vectors(include_str!(..)).handler(f)`; use `.handler_async(f)` when it reads chain state through `ctx.rpc(..)`.
- Add one `.api(..)` line to `engine()` in `packages/<chain>/core/src/lib.rs`. No route code: the Worker is `fnchain_shared_edge::serve::serve(&engine(), req, env)` and the gateway routes from the catalog.
- Add the catalog `versions` entry for the major (`status`, `credit_tier`, `released_at`) — see `catalog-update`.
- A breaking change is a new major: a second builder with `"2.0.0"`, a new catalog version, the old one kept until sunset (ADR-025). A compatible change bumps the minor (schema changed) or patch (same schemas).

## 5b. Job APIs (`runtime: queue-r2`, `(job)` endpoint)
- Build with `.job(validate, run)` instead of `.handler(..)`. `validate(&In) -> Result<JobPlan, ApiError>` is cheap and does no I/O: it checks shape and size limits (`units` = rows or blocks, `uploads` = ids it will read) and runs at submit time. `run(In, Ctx, Rc<dyn JobIo>)` reads uploads in chunks (`io.open_upload`), writes the one result file (`io.create_output`, then `finish(rows)`), reports progress, and returns a small summary.
- Never hold a whole upload or result in memory (128 MB): stream it. Money stays integers as strings.
- Vectors may carry `uploads` (`{id: text}`, served in 7-byte chunks unless `chunk` is set) and a `dataset` the result file must equal. Record node answers as `rpc`.
- Nothing else to write: the jobs Worker queues, runs and bills it (`packages/jobs`, internal-contracts §8.1). A new domain with job APIs adds its `engine()` to `engines()` in `packages/jobs/workers/jobs/src/lib.rs`.

## 5c. Heavy APIs (ADR-045)
- The Workers Free plan allows about 10 ms of CPU per call. Time the new API with `cargo run -q --release -p fnchain-engine-host -- bench` after adding cases near its input limits to `packages/host/containers/engine-host/src/stress.rs`; for the real number run `fnchain-engine-host cases` and `scripts/engine-timing.ts` against `wrangler dev` (MEM-046 has the method). Above 8 ms in workerd (worst-case median), set `"host": "vps"` on the catalog version (`catalog-update`); the Worker then forwards the call to the engine host and the code does not change.
- A new domain adds its `engine()` to `engines()` in `packages/host/containers/engine-host/src/lib.rs` and its error registry to `registries()` in `packages/jobs/workers/jobs/src/host.rs`.

## 6. Metering and limits
- Credits come from the API's `credit_tier` via `packages/pricing/credit-tiers.json`. Do not hard-code numbers.
- Check plan access: LITE cannot call `heavy`, `container` (`forbidden_tier`).
- Apply benefit effects if relevant (e.g. `pnl_unlimited`, `wallet_x2`), from `packages/pricing/benefits.json`.

## 7. Verify
```bash
cargo fmt --all && cargo clippy --all-targets -- -D warnings && cargo test -p <crate>
cargo build -p <worker> --target wasm32-unknown-unknown --release   # check size against budget
bun run gate   # the release gate: lines, comments, fmt, clippy, tests, catalog, pricing, docs
```
Then call it locally with `wrangler dev` and confirm `X-Credits-Used` matches the tier.

## 8. Errors, spec and docs (ADR-020, ADR-022)
- Every error the API can return is a registered code: declare domain codes with `fnchain_shared_core::errors!` in `packages/<chain>/core/src/errors.rs` (`<chain>.<name>`, title, description, fix, retryable, since). Build errors only with `ApiError::new(&errors::X, msg)`.
- The engine is the spec: summary, description, types, errors and vectors come from the builder. List a new domain's `engine()` and error registry in `packages/docs/generator/src/registry.rs`.
- `bun run docs:build` regenerates the error pages, OpenAPI, the API's per-version pages, `versions.lock.json`, `llms.txt`, `llms-full.txt`, the MCP data (`mcp.json`) and the search documents (`search.json`, ADR-048). Write the summary and field descriptions in the words an agent would search with: `packages/agents/core/tests/search.rs` requires the API to be found by its id, its name and every word of its summary, and a short id part may need an entry in `search/vocab.rs` (`EXPANSIONS`). The API appears in MCP as resource `<chain>.<area>`, action `<action>`. Commit the generated files: the release gate runs `docs:check`.
- No file of 1,000 lines or more, no TODO-style markers (ADR-021).
- If you learned a library quirk or measured a cost, add a MEM note in `governance/memory/` (see `update-memory`).

## 9. Image and document APIs (ADR-043)
- Build the SVG with `fnchain_shared_render::Svg` and finish with `image::finish`; the output type is `ImageOut` (inline PNG base64 or SVG text). Use only `+ - * /` and `sqrt` in layout.
- Read the perk flag from `ctx.white_label` (a `handler_async` handler gets the `Ctx`); drop the Fnchain mark when it is true.
- Documents lay out A4 SVG pages with `packages/util/core/src/docs/layout.rs` and call `docs::pdf_file(pages, title)`; vectors pin the PDF's SHA-256 (the bytes repeat). Look at a PDF with `pdftoppm -png`.
- Vectors: `output_digest` pins a large string by SHA-256, `ctx: { "white_label": true }` sets the perk. Regenerate outputs with the crate's `--example util_vectors` or `solana_vectors`, then look at the PNGs it writes before committing a changed digest.
- Every image and document prints `fnchain_shared_render::brand::DISCLAIMER` (use `brand::disclaimer` and reserve its height with `disclaimer_height`; document pages get it from `docs::layout::Doc::finish`) and returns it in a `disclaimer` field. White label never removes it. If you change the text, change `packages/web/lib/legal.ts` too; a web test compares them.
