# DEC-059 · Public RPC endpoints first, split by chain

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("search toàn bộ public RPC, (non-archival) em nhé, lưu lại để sử dụng, split by chains")
- Supersedes: DEC-004 (RPC providers per chain)
- Depends on: ADR-017

## Decision
- At launch Snapfzz reads chain data from free, keyless, non-archival public RPC endpoints. No paid provider for now.
- The endpoints live in `packages/catalog/rpc/<chain>.json` (`evm.json` keyed by chain id; `solana`, `sui`, `ton`, `bitcoin`). `scripts/rpc-probe.ts` finds and checks them (right chain, near the head, which methods work, the `eth_getLogs` range) and rewrites the files.
- A Worker secret `RPC_<NETWORK>` (for example `RPC_EVM_1`) takes precedence when set; otherwise Workers use the listed endpoints in order, with failover.
- Endpoints that stop answering are dropped on the next probe. Blast had no working public endpoint on 2026-12-06. Sui retired JSON-RPC on public fullnodes, so Sui uses the public GraphQL endpoint.
