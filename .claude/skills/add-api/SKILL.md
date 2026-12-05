---
name: add-api
description: Implement one API from the catalog end to end (Rust types, logic, Worker route, golden vectors, metering, docs). Use when asked to build, implement or ship an API listed in packages/catalog/apis.json.
---

# Add an API

Every API is a pure function: input → output ([ADR-001](../../../governance/adrs/ADR-001-functional-apis-only.md)). Our code is Rust ([ADR-005](../../../governance/adrs/ADR-005-stack-rust-backend-nextjs-frontend.md)).

## 1. Find it in the catalog
- Look up the entry in `packages/catalog/apis.json` by `id` (e.g. `solana.tx.decode`). Note `endpoint`, `chain`, `credit_tier`, `runtime`, `dependencies`.
- Not in the catalog? Add it first with the `catalog-update` skill. Never ship an API that is not in the catalog.

## 2. Define the types (packages/<chain>/core)
- Request and response structs in `packages/<chain>/core/src/<area>/types.rs` with `serde::{Serialize, Deserialize}` and `schemars::JsonSchema`. Use `#[serde(deny_unknown_fields)]` on requests.
- Amounts as strings of integers in the smallest unit (wei, lamports, nanoton, MIST, sats) plus a decimal string for display. Never floats for money.
- Add a short `summary: Option<String>` to responses where it helps an agent.

## 3. Write the logic (pure)
- `packages/<chain>/core` has no network, clock or randomness. Inputs it needs from the chain (pool state, ALTs, IDL) are function parameters.
- Must compile for `wasm32-unknown-unknown` when the runtime is `worker`: `cargo build -p <crate> --target wasm32-unknown-unknown`.
- Reject key-like inputs (`forbidden_secret`) — see [ADR-006](../../../governance/adrs/ADR-006-non-custodial-no-private-keys.md).

## 4. Golden vectors first
- Put fixtures in `packages/<chain>/vectors/<api-id>.json` (ADR-019): `[{ "name", "input", "output", "source" }]`. Source = spec, reference implementation or on-chain tx/account with its hash.
- Write the test that loops over vectors before the implementation. Add property tests (`proptest`) for math: AMM, fees, Merkle.
- Quotes must match on-chain results to the smallest unit (NFR-COR-2).

## 5. Wire the route (packages/<chain>/workers/chain-<chain>)
- Add the handler for the catalog `endpoint`. Parse → validate (schema) → call crate → serialize.
- If it needs RPC, use `packages/shared/rpc` (multi-provider, failover). Never call providers directly.
- The gateway handles auth, credits and rate limit; the chain Worker trusts the gateway via service binding only.
- Runtime not `worker`? Implement as a job (`packages/jobs/workers/jobs`, `packages/<domain>/containers/*`) per [ADR-007](../../../governance/adrs/ADR-007-async-jobs-and-gpu.md): `202` + `job_id`, refund on failure.

## 6. Metering and limits
- Credits come from the API's `credit_tier` via `packages/pricing/credit-tiers.json`. Do not hard-code numbers.
- Check plan access: LITE cannot call `heavy`, `container`, `gpu` (`forbidden_tier`).
- Apply benefit effects if relevant (e.g. `pnl_unlimited`, `wallet_x2`), from `packages/pricing/benefits.json`.

## 7. Verify
```bash
cargo fmt --all && cargo clippy --all-targets -- -D warnings && cargo test -p <crate>
cargo build -p <worker> --target wasm32-unknown-unknown --release   # check size against budget
bun run gate   # the release gate: lines, comments, fmt, clippy, tests, catalog, pricing, docs
```
Then call it locally with `wrangler dev` and confirm `X-Credits-Used` matches the tier.

## 8. Errors, spec and docs (ADR-020, ADR-022)
- Every error the API can return is a registered code: declare domain codes with `gbx_shared_core::errors!` in `packages/<chain>/core/src/errors.rs` (`<chain>.<name>`, title, description, fix, retryable, since). Build errors only with `ApiError::new(&errors::X, msg)`.
- Declare the live API as an `ApiSpec` in `packages/<chain>/core/src/spec.rs` (summary, description, input and output types, domain errors, golden vectors as examples), and list the crate in `packages/docs/generator/src/registry.rs` if it is new.
- `bun run docs:build` regenerates the error pages, OpenAPI, API page, `llms.txt` and the MCP data (`mcp.json`). The API appears in MCP as resource `<chain>.<area>`, action `<action>`. Commit the generated files: the release gate runs `docs:check`.
- No file of 1,000 lines or more, no TODO-style markers (ADR-021).
- If you learned a library quirk or measured a cost, add a MEM note in `governance/memory/` (see `update-memory`).
