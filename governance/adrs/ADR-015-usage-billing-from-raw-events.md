# ADR-015 · Usage billing from raw events

- Status: Accepted
- Date: 2026-12-05

## Context
The owner decided on 2026-12-05: to keep billing from becoming a bottleneck, every request is written raw, and an indexer crawls and aggregates the events to compute billing correctly.

The earlier design ([ADR-014](ADR-014-workers-per-module-and-split-data-stores.md), Phase 0 design §4) charged each call through the AccountDO (`reserve` and `commit`). That is two calls to one object per request, and an object handles only about 1,000 req/s.

## Decision
Details in [`governance/product/design/architecture.md`](../product/design/architecture.md) §3.
1. **Raw event per request.**
   - The gateway appends one raw event per request (success, failure or rejection) to Basin Pipelines `raw_events` (Iceberg, permanent).
   - The event id is the request id.
   - On failure the event is retried, then sent to Queue `events-fallback`, which replays it.
   - The raw log is the source of truth for usage billing.
2. **Admission by lease.**
   - The AccountDO leases blocks of credits to gateway isolates, taken from the balance. Leases never exceed the balance plus the remaining cap.
   - The gateway admits requests from its local lease and rate bucket, with no per-request database or DO write.
3. **Indexer aggregates.**
   - Every minute it reads closed 1-minute windows (5 min allowed lateness), counts `DISTINCT event_id` on successful calls, and applies pricing with the event's `pricing_version`.
   - It settles each account with an idempotent `ref`, and writes the Iceberg billing tables and the D1 read shards.
   - A daily reconciliation recomputes each day from the raw log and posts any difference as an adjustment.
4. Analytics Engine is for live dashboards only and is never used for billing.

> [ADR-016](ADR-016-data-placement-d1-records-r2-chain-data.md) moves the ledger record to D1 `ledger`: one usage row per account per hour. The AccountDO becomes a cache that can be rebuilt.

## Consequences
- Request-path throughput is bounded by Pipelines ingest (1 GB/s per stream), not by D1 or a Durable Object.
- Billing totals settle about 6 minutes after the call. The cap is still never overspent, because leases are taken from the balance first. An account near zero may be refused slightly early while leases are out.
- Retries can create duplicate events; they are removed by `event_id` at aggregation.
  - A lost event (both paths fail) leaves a call unbilled, which errs toward the customer. It raises an alert.
- `X-Credits-Remaining` becomes approximate.
- Supersedes:
  - SRS FR-CR-3 and FR-CR-4 as written (updated);
  - the per-request `reserve`/`commit` in the Phase 0 design §3–§4.
- Open:
  - Basin SQL limits are not verified. The fallback is sharded Queues aggregated in memory.
  - There is no typed Pipelines binding in workers-rs. Rust calls the binding through a `wasm-bindgen` extern (Phase 0 spike), with HTTP ingest as the fallback.
