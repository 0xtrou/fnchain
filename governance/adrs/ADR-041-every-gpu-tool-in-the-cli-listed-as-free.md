# ADR-041 · Every GPU tool runs in the CLI and is listed as free

- Status: Accepted
- Date: 2026-12-06
- Supersedes in part: [ADR-040](ADR-040-salt-and-vanity-tools-run-locally.md) (its scope), [ADR-007](ADR-007-async-jobs-and-gpu.md) (the `external-gpu` runtime)
- Builds on: [DEC-062](../decisions/DEC-062-all-gpu-tools-in-the-cli-free-and-listed.md)

## Context
ADR-040 moved the salt and vanity tools to the customer's machine. The founder extended it to every GPU tool and asked that they are shown as free on the docs and the marketing pages (DEC-062).

## Decision
1. **Scope.** All four catalog entries with runtime `external-gpu` run in the CLI: `evm.create2.salt`, `evm.create3.salt`, `multi.vanity.address`, `multi.zk.prove`. The runner rules of ADR-040 apply to each (pinned checksum, signature, result check, no key material leaves the machine).
2. **ZK proving** runs the customer's own Circom, Noir or SP1 toolchain through the CLI. Proving cost and hardware needs are unmeasured; a customer without a strong machine may find it slow.
3. **No hosted GPU.** No provider, no quote, no `gpu` credit tier in use. The `external-gpu` runtime and the `gpu` tier become unused.
4. **Listed as free.** The catalog marks each of these tools as free and local. The docs and the marketing pages (home, catalog, pricing) show them as free CLI tools, with no credit price.

## Consequences
- Zero GPU spend and no provider to run. Phase 4 (SRS) loses quotes and the GPU pool.
- Follow-ups, each through its own skill and not part of this record:
  - `catalog-update`: a runtime and tier value for free local tools. Code that reads the runtime or tier must handle it: `packages/shared/core/src/catalog.rs`, the gateway (`plan.rs`, `meta.rs`, `call.rs`), the MCP pages (`packages/agents/core`), the CLI `discover` command, and on the web the catalog, API docs, pricing and home pages;
  - `pricing-config`: retire the `gpu` tier and settle the vanity perk and gacha reward (DEC-060);
  - docs: the API reference is generated from the engines (ADR-020), and a local tool has no engine, so the generator needs a source for these pages;
  - the CLI: the runners, scoped `cli`.
- A free tool needs no credits, so FR-CR-* and the billing rules do not apply to it.
