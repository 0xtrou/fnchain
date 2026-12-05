# MEM-014 · Chain runtimes and node sizes

- Date: 2026-12-05.
Details and URLs in ADR-017.
- **EVM:** revm 43.0.3 (repo tag v120) is `no_std`.
  - A minimal wasm32 build with `--no-default-features` is 564 KB.
  - The default features pull in the C libraries c-kzg and blst.
  - alloy 2.7.0.
- **Solana:**
  - LiteSVM 0.18.3: the wasm32 build compiles (5.4 MB, needs getrandom js shims) but has not been run.
  - Mollusk 0.18.1 on agave 4.4.2 fails on 32-bit targets.
  - The solana-sbpf JIT is x86_64 only.
  - platform-tools v1.58 is 531 MB.
- **TON:**
  - `@ton/sandbox` 0.45.0 ships the official emulator as Emscripten wasm (6.8 MB).
  - tycho-vm 0.3.7 (Broxus) compiles for wasm, but its README notes differences from TVM; TON mainnet compatibility is unproven.
  - Tycho is its own network.
- **Sui:**
  - JSON-RPC has been off on Foundation mainnet nodes since late July 2026. Use gRPC `SimulateTransaction`.
  - The execution and indexer crates are git-only (mainnet-v1.85.2).
- **Bitcoin:** `bitcoin` 0.32.102; `bitcoinconsensus` is in maintenance mode; `bitcoinkernel` 0.3.2 is experimental.
- **Node sizes:**

  | Node | RAM | Disk |
  |---|---|---|
  | Reth v2.11.0 full | 8 GB+ | 1.2 TB |
  | Reth v2.11.0 archive | 16 GB+ | 2.8 TB |
  | Reth on Base | 128 GB | — |
  | Agave RPC | 512 GB | — |
  | Firedancer v26.11.1 (serves full RPC) | 256 GB | — |
  | Sui full node | 128 GB | 4 TB+ |
  | TON full node | not stated | 1 TB |
  | Bitcoin Core v32.1 | — | ~750 GB full, ~7 GB pruned |

  - electrs 0.12.1 index is about 10% of the chain.
  - Only Bitcoin fits a 4-core / 8 GB VPS.
- **Indexing:** Yellowstone gRPC v17.0.3. Substreams covers ETH, Base, Solana, and Bitcoin (Pinax); not Sui or TON.
- Related: ADR-017.
