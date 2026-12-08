# DEC-075 · Customers bring their own RPC endpoint (`rpc_url`, FR-API-5)

- Status: Open
- Raised: 2026-12-08, while planning the Solana APIs (`governance/product/design/solana-rollout-plan.md`, section 11).
- **Question:** FR-API-5 says an API that reads chain state MUST accept an optional `rpc_url` override, on PRO and MAX. No package on `main` has it: `rpc_url` appears in the SRS only. Build it, or take it out of the SRS?
- **Notes:**
  - Nothing promises it today. The docs, the pricing page and every request type are built without it.
  - If it is built, the change reaches: the gateway (the plan check, `forbidden_tier` on LITE, and the URL passed to the Worker the way `X-Snapfzz-White-Label` is, `packages/gateway/workers/gateway/src/call.rs:170-186`); the RPC resolver, which gets a third source after the secret and the public directory (`packages/shared/edge/src/rpc.rs`); `Ctx` in the engine; the engine host on the VPS (`packages/host/containers/engine-host/src/native.rs:76-79`); the docs of every API that reads chain state; and one ADR.
  - Security. The caller picks a URL and the platform calls it. On the VPS the host can reach Caddy, the toolchain container and the console, so the override there needs https only, a check that the name does not resolve to a private or loopback address, the resolver's 5 s timeout and a limit on the answer size. An RPC URL often carries the provider's key: the gateway keeps the request body on the raw event (`call.rs:165`), so the URL must be removed or redacted there and never logged. Which addresses a Worker's `fetch` can reach was not checked.
  - Design points still open: one URL for the API's own network, or one per network for the APIs that read several; whether a failing customer endpoint falls back to our endpoints; and whether an answer from a customer endpoint may be cached (NFR-PERF-3).
  - What ships meanwhile: nothing changes. Every API reads through the resolver of ADR-042.
- **Needed by:** Before any page or doc promises it. It does not block the Solana rollout.
- Decided by: — (Founder)
- To decide: write a new DEC record that supersedes this one, then an ADR if it changes the platform.
