# MEM-046 · Engine CPU measured in workerd: six APIs and four jobs are over 8 ms

- Date: 2026-12-06. Source: `snapfzz-engine-host bench` (native) and `scripts/engine-timing.ts` against `bunx wrangler dev` of `snapfzz-evm-chain` (workerd, the release wasm build, `wasm-opt` on). Related: ADR-045, DEC-068, MEM-045, ADR-027.

## Method
- Inputs: every golden vector, plus cases near the documented limits (`packages/host/containers/engine-host/src/stress.rs`): a loop that burns 1M and 30M gas for `evm.vm.execute`; Solidity sources and ABIs scaled 5x and 25x; 48 KB of bytecode; storage layouts of 800 variables; a 20,000-point series; 1,000 paths over 365 periods; a CSV of 50,000 rows. The golden vectors alone are too small to tell (their worst case is about 1 ms).
- Native: opt-level 3, a 4-core container, `bench 9`: nine runs of each input; median of all runs, median of the slowest input ("worst"), slowest single run ("max").
- workerd: 9 runs of each input over HTTP after one warm-up call, minus 3.3 ms, the median of the cheapest API (request and response overhead). workerd does not advance its clock while it computes, so the time is taken from outside. Cases that need recorded node or tool answers are left out. Re-run: `snapfzz-engine-host cases > cases.json`, `bun scripts/engine-timing.ts cases.json http://127.0.0.1:8791 <secret> 9`.
- Threshold: heavy when the worst-case median in workerd is above 8 ms (the platform allows about 10). Raw maxima are noisy (`evm.tx.decode` had a single 13 ms run with a 1.4 ms median) and are shown only for reference.
- **Wasm factor.** workerd over native, worst-case median, on the nine APIs measured in both: hook-salt 9.1, bls 6.7, bytecode.decompile 5.7, abi.sdk 5.6, vm.execute 5.5, contract.diagram 5.3, natspec.docs 5.2, storage.diff 4.0, abi.openapi 3.7. Median 5.5. It is used for the jobs, which could not be run in workerd without D1, R2 and queues.

## Synchronous APIs (ms)
| API | native median | native worst | native max | workerd median | workerd worst | workerd max | host |
|---|---|---|---|---|---|---|---|
| evm.uniswap-v4.hook-salt | 1.81 | 10.41 | 12.06 | 45.6 | 95.0 | 98.3 | vps |
| evm.vm.execute | 0.02 | 13.76 | 14.00 | 0.4 | 75.7 | 78.6 | vps |
| evm.bls.aggregate | 0.21 | 3.28 | 4.74 | 11.9 | 21.9 | 34.6 | vps |
| evm.contract.diagram | 0.02 | 2.06 | 2.31 | 2.3 | 11.0 | 23.5 | vps |
| evm.natspec.docs | 0.00 | 1.85 | 2.22 | 0.7 | 9.6 | 11.2 | vps |
| evm.storage.diff | 0.02 | 2.14 | 2.44 | 0.4 | 8.7 | 14.3 | vps |
| evm.abi.openapi | 0.06 | 1.41 | 1.94 | 0.9 | 5.3 | 5.6 | worker (watch) |
| evm.abi.sdk | 0.00 | 0.84 | 1.21 | 1.2 | 4.7 | 6.7 | worker (watch) |
| evm.bytecode.decompile | 0.11 | 0.50 | 0.84 | 1.3 | 2.9 | 5.0 | worker |
| evm.calldata.encode | 0.00 | 0.01 | 0.02 | 0.7 | 1.8 | 3.1 | worker |
| evm.codec.rlp-ssz | 0.00 | 0.00 | 0.01 | 0.7 | 1.5 | 6.3 | worker |
| evm.tx.decode | 0.00 | 0.13 | 0.25 | 1.1 | 1.4 | 13.0 | worker |
| evm.sig.verify | 0.13 | 0.15 | 0.19 | 0.8 | 1.1 | 3.9 | worker |
| evm.liquidation.price | 0.00 | 0.00 | 0.01 | 0.6 | 1.1 | 4.3 | worker |
| evm.aa.userop | 0.01 | 0.03 | 0.08 | 0.4 | 0.8 | 6.5 | worker |
| evm.proof.verify | 0.00 | 0.02 | 0.05 | 0.3 | 0.6 | 2.9 | worker |
| evm.tx.batch | 0.00 | 0.01 | 0.03 | 0.5 | 0.6 | 2.6 | worker |
| evm.amm.quote | 0.00 | 0.00 | 0.01 | 0.4 | 0.6 | 2.6 | worker |
| evm.route.split | 0.00 | 0.02 | 0.03 | 0.3 | 0.4 | 3.8 | worker |
| evm.storage.slot | 0.00 | 0.00 | 0.02 | 0.0 | 0.3 | 2.7 | worker |
| evm.fee.l2, evm.source.compile, evm.source.verify | n/a | 0.01 to 0.08 | 0.02 to 0.11 | n/a | n/a | n/a | worker or container; every vector needs recorded node or tool answers, and the CPU part is under 0.1 ms native |

`evm.bytecode.decompile` is under the threshold at 48 KB (repeated runtime code, which has the cost of its length but few distinct selectors); `evm.abi.sdk` and `evm.abi.openapi` are between 4 and 6 ms at 25 times the largest vector ABI. They stay in Workers; moving one is a one-word catalog change (`"host": "vps"`) and a rebuilt `docs`.

## Jobs (native, with workerd estimated at 5.5 times)
| Job | native worst | native max | workerd estimate | note |
|---|---|---|---|---|
| evm.merkle.distribution | 315 | 325 | about 1,700 | 50,000-row CSV; 500,000 rows are allowed |
| evm.lp.backtest | 35.4 | 40.7 | about 195 | 20,000 points; 100,000 are allowed |
| evm.lp.optimize | 12.0 | 13.7 | about 66 | 1,000 paths, 365 periods; 200 million steps are allowed |
| evm.logs.export | 0.07 | 0.14 | not measured | the vectors have a few logs; the time grows with the logs in a block range and the node answers are not available offline, so it moves with the other jobs by design |

Every queue consumer invocation is also limited to the Free plan's CPU, so all four run on the host.

## Other facts
- The host in the Docker image is built with opt-level 3 (the Workers use `z` for size); `z` is about 2 to 3 times slower on the vm and hashing loops.
- Through `wrangler dev` with `ENGINE_HOST_ORIGIN` pointing at a host on loopback, the delegated APIs were answered by the host (its log shows the calls with status 200; the answers themselves are checked against the golden vectors by the host's own test), and with the host stopped the call answered 503 `upstream_unavailable` (retryable) in 0.3 s.
- Jobs through workerd: `wrangler dev` of `snapfzz-jobs-jobs` (local D1, R2 and queue) with the host on loopback ran a 20,000-row `evm.merkle.distribution` job from a 971 KB upload: the Worker streamed the upload from R2 to the host, wrote the streamed result (23 MB, 20,000 lines, the same root as the host's own test) into R2 and the job was `succeeded` about 4 s after it was queued; the host logged one `job_run`. The first build of the wasm jobs Worker takes about 12 minutes.
- Cloudflare closes a proxied response that is silent for 100 seconds (error 524), so the job stream sends a `Ping` frame every 15 seconds while a job computes.
