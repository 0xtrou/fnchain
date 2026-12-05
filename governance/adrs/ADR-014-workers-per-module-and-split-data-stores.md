# ADR-014 · One Worker per module; split write stores and read path

- Status: Accepted
- Date: 2026-12-05

## Context
The owner set the direction on 2026-12-05: each module is its own Worker; the database will be the bottleneck, so the write store for accounts and the write store for indexing must be separate, and reads need their own path.

Cloudflare facts checked the same day:
- A D1 database has one writer and runs queries one at a time: about 1,000 queries/s at 1 ms, 10 GB maximum.
- A Durable Object handles about 1,000 req/s (soft limit).
- KV is eventually consistent (60 s or more) and allows 1 write/s per key.
- Queues take 5,000 messages/s per queue.
- D1 read replication (Sessions API) is still beta.
- Basin Pipelines and Basin Catalog (formerly Pipelines and R2 Data Catalog) are GA, but have no workers-rs binding.

## Decision
Details in [`governance/product/design/architecture.md`](../product/design/architecture.md).
1. **Workers per module:**
   - `gateway`, `mcp`, `auth`, `account`, `billing`, `indexer`, `read`, `jobs`, `web`;
   - one Worker per chain plus `util`.
   Each Worker owns its stores; no two Workers write the same table.
2. **Write store A (accounts):**
   - One SQLite AccountDO per account is the only writer of balances and holds the authoritative ledger.
   - Hot accounts use credit leases.
   - D1 `core` keeps only low-rate global data (accounts, keys, subscriptions, grants, orders, invoices).
3. **Write store B (indexing):**
   - Per-call events go to Basin Pipelines (Iceberg) and to Analytics Engine.
   - AccountDO aggregates go through Queue `ledger` to `indexer`, which writes the permanent ledger copy to Iceberg.
   - No per-request write touches D1.
4. **Read path (CQRS):**
   - `indexer` builds read models in D1 read shards: 64 logical shards mapped to physical databases by config.
   - `read` serves the dashboard from:
     - the read shards;
     - AccountDO (live balance);
     - D1 `core` through the Sessions API;
     - Analytics Engine SQL (live metrics);
     - Basin SQL (history).
   - The gateway's hot path reads only KV and AccountDO.

> Usage billing in points 2 and 3 is refined by [ADR-015](ADR-015-usage-billing-from-raw-events.md): raw events per request, leases for admission, indexer aggregation.
> Point 2 is refined by [ADR-016](ADR-016-data-placement-d1-records-r2-chain-data.md): the credit ledger lives in sharded D1 `ledger`, and the AccountDO is a cache that can be rebuilt.

## Consequences
- Throughput no longer depends on any single database.
- The Phase 0 design changes:
  - `credit_ledger` leaves D1;
  - `billing`, `indexer` and `read` are added;
  - the read shard map ships from day one with one physical database.
- Dashboard numbers lag by about 10–20 s; the live balance is exact.
- Risks:
  - D1 replication is in beta;
  - there is no Pipelines or DO-restore API in Rust (HTTP ingest and a TypeScript admin script instead);
  - credit leases need property tests.
- Hyperdrive + Postgres is not used for now.
- Approved by the owner on 2026-12-05 (Q-15).
