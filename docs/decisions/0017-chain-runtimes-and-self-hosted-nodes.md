# 0017. Chain runtimes and what we self-host

- Status: Proposed
- Date: 2026-12-05

## Context
On 2026-12-05 the owner asked:
- how each chain's runtime (Solana, Solidity/EVM, …) will run;
- which safe, optimized clients to use for heavy APIs that need their own indexer, "like the Rust Ethereum node".

The owner can provide one VPS: 4 cores, 8 GB RAM. Chain data goes to R2 ([ADR-0016](0016-data-placement-d1-records-r2-chain-data.md)).

Facts checked on 2026-12-05 (sources in `memory/learnings.md`):
- **Cloudflare Workers:**
  - script size is 64 MiB uncompressed;
  - 128 MB memory and 1 s startup are the real limits.
- **EVM:**
  - **revm** 43.0.3 is `no_std`. A minimal build for `wasm32-unknown-unknown` is 564 KB (built in this session, not yet run in Workers).
  - Reth, Foundry, Helios and OP use it.
- **Solana:**
  - **LiteSVM** 0.18.3 compiles for wasm (5.4 MB, not yet run).
  - **Mollusk** on agave 4.4 does not compile for 32-bit targets.
  - The sBPF JIT exists only on x86_64; wasm uses the interpreter.
  - `platform-tools` is 531 MB, so it runs in containers only.
- **TON:**
  - The official C++ emulator ships as Emscripten wasm (6.8 MB, inside `@ton/sandbox`).
  - The Rust **tycho-vm** compiles for wasm, but its README notes differences from TVM. TON mainnet compatibility is unproven.
- **Sui:**
  - The execution crates are git-only and there is no wasm path.
  - JSON-RPC is off on Foundation mainnet nodes. Simulation goes through gRPC `SimulateTransaction`.
- **Bitcoin:**
  - `bitcoin` 0.32 (rust-bitcoin) is pure Rust.
  - `bitcoinkernel` 0.3.2 wraps C++ and is experimental.
  - `bitcoinconsensus` is in maintenance mode.
- **Nodes:**

  | Node | RAM | Disk |
  |---|---|---|
  | Reth v2.11 full | 8 GB minimum (16 GB advised) | 1.2 TB |
  | Reth v2.11 archive | 16 GB+ | 2.8 TB |
  | Reth on Base | 128 GB | — |
  | Agave RPC | 512 GB | — |
  | Firedancer | 256 GB | — |
  | Sui full node | 128 GB | 4 TB |
  | TON full node | not stated | 1 TB |
  | TON indexer | 64 GB+ | — |
  | Bitcoin Core | 2 GB | ~750 GB full, ~7 GB pruned |

**What the catalog needs** (99 APIs, `docs/catalog/apis.json`):

| Data a call needs | APIs | Source |
|---|---|---|
| None (pure input → output) | 49 | No chain access |
| Current state, point reads (nonce, fee, blockhash, account, code, one tx) | 27 tagged `RPC`; 9 of them have volume ≥ 4 | Provider RPC |
| History over a range (logs over a block range, an address's tx history) | 2–3: `evm.logs.export` and `multi.ledger.reconcile` (volume 2), partly `multi.ledger.import` | Provider RPC with `eth_getLogs`, Substreams, provider transfer APIs |

The other APIs need compilers, the GPU, a browser, storage, an LLM or JWKS. None needs a node. The 3 Bitcoin APIs are pure.

## Decision
1. **Pure logic runs in Rust Workers** (wasm), as the catalog says: decode, encode, sign-free tx building, math and quotes. No node is involved.
2. **Per-chain runtimes:**

   | Chain | API | Runtime | Engine | State comes from |
   |---|---|---|---|---|
   | EVM | `evm.vm.execute`, simulation | Worker | **revm**, no default features | The caller's state, or an RPC-backed state DB (alloy) on our providers |
   | EVM | `evm.compile`, `evm.source.verify`, `evm.storage.diff`, `evm.decompile` | Container | Native `solc` binaries, pinned and checksummed | — |
   | Solana | `solana.vm.execute` | Container | **LiteSVM** (native, sBPF JIT on x86_64) | Accounts supplied, or fetched over RPC |
   | Solana | `solana.program.build`, `solana.program.verify` | Container | `platform-tools`, pinned | — |
   | TON | `ton.vm.execute` | Container first | The **official emulator** (C++), called from Rust over FFI | Code, data and config supplied |
   | Sui | simulation | Worker | gRPC `SimulateTransaction` on our providers | Provider node |
   | Sui | `sui.move.compile` | Container | Sui CLI, pinned | — |
   | Bitcoin | parsing, PSBT, addresses, xpub | Worker | **rust-bitcoin** | — |
   | Bitcoin | script verification | Not offered | Until `bitcoinkernel` is stable | — |

   - `ton.vm.execute` moves to a Worker only if **tycho-vm** passes golden vectors recorded from mainnet with the official emulator. When this ADR is accepted, the catalog entry changes from `worker` to `container` until tycho-vm passes.
   - Every engine version is pinned. Each engine ships with golden vectors (FR-API-4). An upgrade must replay them.
3. **Heavy chain data: we do not run full nodes for Ethereum, Solana, Sui or TON.** None of them fits a 4-core / 8 GB VPS, and the hardware they need costs far more than providers. Instead:
   - **Ethereum and L2s:**
     - provider RPC (two per chain, Q-4) for `eth_getLogs`, plus revm for simulation;
     - Substreams for large backfills when needed.
     - Reth (with ExEx as an in-process indexer) is the client we choose if we ever self-host. It needs its own server of at least 16 GB RAM and 2–3 TB NVMe.
   - **Solana:** a provider Yellowstone gRPC stream, consumed on the VPS.
   - **Sui:** `sui-indexer-alt-framework` on the VPS, reading checkpoints from the remote checkpoint store, plus provider gRPC.
   - **TON:** the toncenter v3 API, or a provider liteserver.
   - **Bitcoin:** no node at launch, because the 3 Bitcoin APIs are pure. It is the only chain that fits the VPS. Bitcoin Core plus electrs (about 850 GB) is added when an API needs UTXO or address history.
4. **Launch needs no indexer client.** Every chain-data call is a point read, served by provider RPC. The VPS is brought in when the first history API ships (`evm.logs.export` in Phase 2), or when provider costs for those APIs justify it. It will run:
   - stream consumers and indexers in Rust: Yellowstone, Sui checkpoints, log backfills;
   - the Bitcoin node;
   - DuckDB.

   It writes Parquet to R2 under the ADR-0016 rules. Request-time API code never runs on the VPS: Workers and Containers serve requests, and the VPS only prepares data. If the VPS is down, request-time APIs keep working; only datasets lag.

## Consequences
- **Cost:** no 128–512 GB servers. Provider spend (Q-4) and one VPS cover launch.
- **Engine risk:**
  - revm and LiteSVM in wasm are built but not yet run under the 128 MB / 1 s limits.
  - Phase 1 starts with a spike: run each in `wrangler dev` with a 128 MB cap, and record the memory and startup time.
- **TON:** `ton.vm.execute` costs a container until tycho-vm is proven.
- **Sui:** simulation depends on providers, because the Foundation turned JSON-RPC off. Whether a Worker can call gRPC (HTTP/2 trailers) or needs gRPC-web is not verified; the fallback is a small container.
- **Self-hosting Ethereum (Reth):** reopened when provider spend on logs and traces exceeds the cost of a 16 GB / 3 TB server.
- **Order of indexers:**
  1. EVM log backfill, for `evm.logs.export` and `multi.ledger.reconcile`;
  2. Solana stream, only if a history API is added;
  3. a Bitcoin node, only if a UTXO API is added;
  4. Sui and TON last.
- **Owner approval:** Q-16.
