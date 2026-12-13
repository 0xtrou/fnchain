# Public RPC directory

Free, keyless, non-archival RPC endpoints for every network Fnchain serves ([DEC-064](../../../governance/decisions/DEC-064-public-rpc-directory.md)). Workers read them when no `RPC_<NETWORK>` secret is set ([ADR-042](../../../governance/adrs/ADR-042-rpc-resolver-secret-first-public-failover.md)).

| File | What it holds | Written by |
|---|---|---|
| `evm.json`, `solana.json`, `sui.json`, `ton.json`, `bitcoin.json` | endpoints per network, in the order Workers try them; each has `supports` flags | `scripts/rpc-probe.ts` finds and ranks them; `scripts/rpc-provider-test.ts` writes `supports` |
| `methods.json` | per endpoint kind (`evm`, `solana`, `ton`, `sui-graphql`, `bitcoin-rpc`, `esplora`): the probes of each capability, and which capability each RPC method belongs to | by hand |
| `needs.json` | the RPC methods each catalog API needs (every API with the `RPC` dependency in `apis.json`) | by hand |

`methods.json` and `needs.json` are the one source of truth. The test and the Worker resolver (`packages/shared/edge/src/rpc.rs`, compacted at build time by `packages/shared/edge/build.rs`) both read them; no method list is repeated per endpoint.

## Capabilities (`supports`)

A capability is true when every probe of it passes. `logsRange` is the widest `eth_getLogs` block range that worked (0 when none).

| Capability | Kinds | Probes |
|---|---|---|
| `read` | all | chain id and head, block, balance, code, storage, nonce, gas price (EVM); slot, blockhash, accounts, balance (Solana); masterchain, address information (TON); object, checkpoint (Sui); chain info, block count and hash, mempool (Bitcoin); tip and address (Esplora). On EVM the chain id must match. |
| `call` | evm | `eth_call`, `eth_estimateGas` |
| `fees` | all | `eth_maxPriorityFeePerGas`, `eth_feeHistory`; `getRecentPrioritizationFees`; `getConfigParam`; `referenceGasPrice`; `estimatesmartfee`; `/fee-estimates` |
| `tx` | evm, bitcoin-rpc | `eth_getTransactionByHash`, `eth_getTransactionReceipt`; `getrawtransaction` |
| `history` | solana, ton, esplora | `getSignaturesForAddress`; `getTransactions`; `/address/{address}/txs` |
| `getProof` | evm | `eth_getProof` |
| `logsRange` | evm | `eth_getLogs` over 10, 100, 1,000, 5,000, 10,000 blocks |
| `trace`, `debug` | evm | `trace_call`; `debug_traceCall` |
| `bundler` | evm | `eth_supportedEntryPoints` (a bundler is never taken from this list; see below) |
| `batch` | evm | a JSON-RPC batch of two calls |
| `runGetMethod`, `utxo` | ton, esplora | `runGetMethod`; `/address/{address}/utxo` |

An endpoint with no `supports` serves nothing until the test has run on it. A new endpoint from `rpc-probe` needs `bun run rpc:test`; the probe keeps the flags of endpoints that stay listed.

## Commands

```bash
bun run rpc:probe                      # find and rank endpoints (DEC-064); rewrites the five files
bun run rpc:test                       # test every endpoint, write supports flags, print the matrices
bun run rpc:test --dry                 # same, write nothing
bun run rpc:test --only evm:8453       # only networks whose name contains the text
bun run rpc:check                      # offline gate: flags on disk vs needs, apis.json and the Rust .rpc( calls
bun run rpc:check --live               # probe first (writes nothing), then check
```

`rpc:check` fails when an API has no working endpoint on its main network, when `needs.json` and `apis.json` disagree, or when the Rust code calls an RPC method that `methods.json` or `needs.json` does not list. The main networks are `evm:1`, `solana:mainnet`, `ton:mainnet`, `sui:mainnet`, `bitcoin:mainnet`; an API can name another in `needs.json` (`evm.fee.l2` uses `evm:8453`).

The test is re-runnable and writes nothing when no flag changed. Public endpoints rate limit, so a failed probe is asked once more after two seconds, and an endpoint near its limit can still flip a flag between runs: run it again before trusting a single change.

## What a Worker does

1. `RPC_<NETWORK>` (for example `RPC_EVM_1`) first, when the secret is set.
2. Then the endpoints of that network whose `supports` cover the method (`eth_getProof` needs `getProof`; `eth_getLogs` needs `logsRange` at least the requested block range), in the listed order.
3. On a network error, a timeout, a non-2xx status (429 and 5xx above all), invalid JSON, method not found, a rate-limit message or a missing trie node, it tries the next endpoint, at most three per call. A JSON-RPC error that is an answer (`execution reverted`) is returned as it is.
4. An endpoint that failed is tried last for 30 seconds in that isolate.
5. A bundler (`BUNDLER_EVM_<id>`) never falls back to a public node.
6. Nothing answered: `upstream_unavailable`, with no credits used.

The files are compiled into the Worker (13 KB after `build.rs` drops everything but the JSON-RPC endpoints and the flags that are on). Edit a file, rebuild, redeploy; there is no runtime fetch.
