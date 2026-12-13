# jobs

Queued APIs (runtime `queue-r2`, [ADR-007](../../governance/adrs/ADR-007-async-jobs-and-gpu.md)): the call answers `202`, a queue consumer runs the job, the result is a file in R2.

- `core/`: pure Rust. The job record and its views (`model.rs`), the limits and decisions (`flow.rs`: idempotency keys, R2 keys, retry delays, the row limit of a monthly free call), and the `jobs.*` error registry.
- `workers/jobs/` (`fnchain-jobs-jobs`, port 8796): submit, the two queue consumers, job status and results, uploads. It runs the job APIs of every domain (`engines()` in `lib.rs`; today the EVM engine).
- `migrations/0700_jobs.sql`: tables `job` and `upload` in `fnchain-core`.

How a job runs, the credit flow and the endpoints are in [`internal-contracts.md`](../../governance/product/design/internal-contracts.md) §8.1. In short:

1. The gateway reserves credits (held for up to 2 hours) and calls `POST /internal/jobs/submit`. The jobs Worker validates the input, writes the job to D1, queues it, and answers `202`.
2. The consumer claims the job in D1, runs the API's code against R2 (uploads read in chunks, the result written as a multipart object), and writes the outcome to D1.
3. Success commits the credits, failure releases them, and either sends the one raw usage event.

A job API is an ordinary engine API built with `Api::builder::<In, Out>(..).job(validate, run)` ([ADR-027](../../governance/adrs/ADR-027-api-engine-factory-builder.md)). `validate` checks shape and size limits at submit time; `run` writes through `JobIo` (uploads in, one result file out, progress) and reads nodes through `ctx.rpc`. The golden-vector runner runs the same code against `MemIo`, so a vector can include `uploads` and check the result file. A job API is never served by the domain Worker's `/internal/call`.

Perks: `priority_queue` (plan MAX, the benefit, or the `priority_30d` draw trial) sends jobs to `fnchain-jobs-priority`; the monthly free call (`monthly_free_calls`, `merkle_monthly`) and the draw reward `merkle_1` (`free_jobs`) make a job free.

Run locally: `RPC_EVM_1=http://127.0.0.1:8545 bun run dev:stack --detach` (with `anvil` running for `evm.logs.export`). Tests: `cargo test -p fnchain-jobs-core`; the APIs' on-chain tests are in `packages/evm/core/tests/jobs_onchain.rs`.
