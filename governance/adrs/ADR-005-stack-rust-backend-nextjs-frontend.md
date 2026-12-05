# ADR-005 · Rust backend, Next.js frontend, TypeScript for everything else

- Status: Accepted
- Date: 2026-12-03

## Context
The owner set the stack: backend in Rust, frontend in Next.js, and TypeScript everywhere else.

## Decision
- **Backend (all our server code): Rust.**
  - Workers: `workers-rs` (`worker` crate) compiled to `wasm32-unknown-unknown`.
  - Chain logic: Rust crates. Candidates: `alloy` (EVM), the split `solana-*` crates (Solana), `tonlib-core` (TON cells/BOC), `sui-sdk-types` and `bcs` (Sui), `bitcoin` (BTC), `resvg`/`tiny-skia` (images), `schemars` + `serde` (schemas).
  - Containers: Rust services (e.g. `axum`) that may call third-party toolchains as subprocesses.
  - MCP server: Rust.
- **Frontend: Next.js** (App Router, TypeScript, React Server Components), deployed on Cloudflare with `@opennextjs/cloudflare`. Dashboard, docs and marketing in one app.
- **Everything else: TypeScript.** Scripts (`scripts/*.ts`, run with Node's type stripping), the generated SDK (`packages/sdk-ts`), tests of TS code. No plain `.js` / `.mjs` files.
- Package managers: `cargo` workspace and `pnpm` workspace.

## Consequences
- Each chain crate must compile to `wasm32-unknown-unknown`; check this before choosing a dependency (no `tokio` runtime, no native TLS, use `getrandom` with the `js`/wasm feature).
- APIs whose only good implementation is a non-Rust tool (Tact, solc, Anchor) run in containers, not Workers.
- Request/response types are written once in Rust and flow to JSON Schema → OpenAPI → TS SDK and the Next.js app.
