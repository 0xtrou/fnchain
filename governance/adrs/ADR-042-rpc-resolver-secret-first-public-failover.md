# ADR-042 · RPC resolver: secret first, then the public directory with failover

- Status: Accepted
- Date: 2026-12-06
- Builds on: [DEC-064](../decisions/DEC-064-public-rpc-directory.md), [ADR-017](ADR-017-chain-runtimes-and-self-hosted-nodes.md), [ADR-027](ADR-027-api-engine-factory-builder.md), [ADR-010](ADR-010-catalog-and-config-as-source-of-truth.md)

## Context
- DEC-064 chose free public RPC endpoints, kept in `packages/catalog/rpc/*.json`, with `RPC_<NETWORK>` taking precedence. Until now a Worker only read the secret; without it `evm.sig.verify`, `evm.fee.l2` and the other node-reading APIs answered `upstream_unavailable`.
- Public endpoints differ: on 2026-12-06 only some serve `eth_getProof`, tracing or wide `eth_getLogs` ranges (MEM-040). Sending every call to the first one would break the APIs that need more.

## Decision
1. **One resolver** in `snapfzz-shared-edge` (`rpc.rs`), behind `EdgeRpc`, so no API or Worker changes.
2. **Order:** the secret (`RPC_<NETWORK>`) first; then the public endpoints of the network that support what the method needs, in the listed order. Endpoints that just failed go last for 30 seconds (memory per isolate).
3. **Capabilities from the catalog.** `packages/catalog/rpc/methods.json` maps each RPC method to a capability and `scripts/rpc-provider-test.ts` writes the measured `supports` flags on every endpoint. The Worker embeds the directory at build time (`build.rs` compacts it to about 13 KB). A method that is not in `methods.json`, and an endpoint with no flags, never reach a public node. `eth_getLogs` also needs `logsRange` at least the requested block range.
4. **Failover** on a network error, a timeout (5 s), a non-2xx status, invalid JSON, method not found, a rate-limit message or a missing trie node, at most three endpoints per call. A JSON-RPC error that is an answer is returned, not retried.
5. **Bundlers have no public fallback.** `BUNDLER_EVM_<id>` is the only source for `bundler:` calls.
6. **One list of methods per API** in `packages/catalog/rpc/needs.json`. `bun run rpc:check` fails when an API with the `RPC` dependency has no working endpoint on its main network, when the file and `apis.json` disagree, or when the Rust code calls a method the files do not list.
7. Only networks in `networks.rs` can be called (L8). Solana, TON and Bitcoin endpoints are in the directory and in the build; they become callable when `add-chain` adds their networks to that list. Sui GraphQL and Esplora REST are not JSON-RPC and are not in the resolver.

## Consequences
- With no secret set, the EVM APIs work on every network that has a listed endpoint. A paid node can still be added per network later by setting the secret; it is tried first and the public list backs it up.
- Public endpoints rate limit and change. The directory and flags are rebuilt with `rpc:probe` and `rpc:test`, then the Workers are redeployed.
- A call can use up to three subrequests.
- Blast (`evm:81457`) has no public endpoint; its APIs answer `upstream_unavailable` until a secret is set.
