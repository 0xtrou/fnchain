# ADR-009 · Monorepo with one crate and one Worker per chain

- Status: Accepted. The folder layout is superseded by [ADR-018](ADR-018-repo-layout-mirrors-gumpbox-hq.md); the one-crate-and-one-Worker-per-chain rule stands.
- Date: 2026-12-03

## Context
A single Worker bundling every chain library would exceed the 1 s startup and size limits and make every deploy risky.

## Decision
Target layout:

```
apps/
  web/                  Next.js (dashboard, docs, pricing) — TypeScript
workers/
  gateway/              Rust: auth, credits, rate limit, routing, jobs API, x402
  chain-evm/            Rust: EVM APIs (service binding from gateway)
  chain-solana/
  chain-ton/
  chain-sui/
  chain-bitcoin/
  util/                 Rust: chain-agnostic APIs (cards, charts, pay links, timelock, VRF…)
  jobs/                 Rust: queue consumers and Workflows
  mcp/                  Rust: MCP server
crates/
  core/                 shared types, errors, credit tiers, schema helpers
  evm/ solana/ ton/ sui/ bitcoin/   pure logic, no I/O, wasm-compatible
  render/               resvg-based image rendering
  rpc/                  multi-provider RPC client (fetch-based on wasm)
containers/
  toolchain-evm/ toolchain-solana/ toolchain-sui/ toolchain-ton/ media/ zklogin/
packages/
  sdk-ts/               generated TypeScript SDK
config/pricing/         plans, credit tiers, benefits, gacha (JSON)
docs/                   SRS, ADRs, catalog
memory/                 project memory for agents
scripts/                TypeScript tooling
```

Rules: `crates/<chain>` holds pure logic with no network or runtime code, so it is testable natively and compiles to WASM. `workers/chain-*` are thin HTTP adapters. No chain crate depends on another.

## Consequences
- Small, independently deployable Workers; the gateway reaches them through service bindings (no extra request cost).
- Shared logic is tested once in `crates/` with `cargo test`.
