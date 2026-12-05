# ADR-016 · Data placement: D1 for user and transactional records, R2 for chain data

- Status: Accepted
- Date: 2026-12-05

## Context
The owner decided on 2026-12-05:
- User and transactional data, which is important, lives in D1.
- Chain data, which is written once, goes to S3-compatible object storage to save money.
- The owner can also provide one VPS with 4 cores and 8 GB RAM. It would mount object storage through rclone.

[ADR-014](ADR-014-workers-per-module-and-split-data-stores.md) and [ADR-015](ADR-015-usage-billing-from-raw-events.md) put the authoritative credit ledger in each account's Durable Object (SQLite). There is no point-in-time-restore API for Durable Objects in workers-rs, so a lost or corrupted object would need a TypeScript admin script to recover.

Object storage mounted with rclone (FUSE) does not behave like a disk:
- Objects cannot be partly rewritten, so changing a few bytes re-uploads the whole file.
- `fsync` and file locks are not real.
- Reads that miss the cache take tens to hundreds of milliseconds.

Databases that update pages in place or use mmap (SQLite, Postgres, MDBX, RocksDB) can be corrupted or become very slow on such a mount.

## Decision
Details in [`governance/product/design/architecture.md`](../product/design/architecture.md) §3.4, §3.5 and §4.1.

1. **D1 is the system of record for user and transactional data.**
   - D1 `core` holds accounts, keys, subscriptions, agent grants, orders, invoices and promotion redemptions.
   - D1 `ledger` holds the credit ledger. It uses its own 64-logical-shard map (`hash(account_id) mod 64`), kept apart from the read shards. A ledger row records:
     - grants, top-ups, refunds, gacha rewards and adjustments, written when they happen;
     - usage, one row per account per hour, written by `indexer`.
   - Every ledger row has a unique `ref`, and inserts ignore duplicates. A balance is the sum of the account's ledger rows.
2. **AccountDO becomes a rebuildable cache** for the live balance, leases, per-minute settlements and caps.
   - Grants and hourly usage rows: D1 `ledger` first, then the AccountDO. Per-minute settlements go only to the AccountDO, and are folded into the next hourly ledger row.
   - If an AccountDO is lost, it is rebuilt from the D1 ledger plus the minute aggregates since the last hour that was written to the ledger.
3. **R2 (S3-compatible, no egress fees) holds chain data and other write-once data:**
   - exported logs and decoded events;
   - snapshots and backtest inputs;
   - job results;
   - raw events and billing tables (Iceberg, ADR-015).

   Format: Parquet, partitioned by chain, dataset and date. Queries run with DuckDB on the VPS or with Basin SQL. User and transactional data is never stored only in R2.
4. **The VPS keeps its working databases on its local disk, never on an rclone mount.**
   - It backs them up continuously to R2: Litestream for SQLite, WAL-G or pgBackRest for Postgres.
   - Finished datasets are published to R2 as Parquet.
   - `rclone mount` with `--vfs-cache-mode full` and a cache size limit is used only for files that are read often and rarely changed: snapshots, toolchains, job inputs.
5. **Backups.**
   - D1 uses Time Travel for point-in-time restore.
   - A daily export of `core` and `ledger` goes to R2.

## Consequences
- The ledger can be audited and restored with D1 tools. Durable Object storage no longer holds anything that cannot be rebuilt. This removes risk R-8.
- Load on D1 `ledger`: one row per active account per hour, plus grants. At 20,000 active accounts that is about 480,000 rows a day, roughly 100–150 MB a day before compaction.
  - Hourly usage rows older than 13 months are compacted into monthly rows. Minute detail stays in Iceberg.
  - At launch, all 64 logical shards map to 1 physical database.
- The live balance is still exact through the AccountDO.
- Settlement writes two stores. The order (D1 first) and idempotent `ref`s make retries safe. The daily reconciliation checks that each AccountDO matches its D1 ledger.
- Chain data costs storage only. Reading it from Workers, the VPS or a laptop costs no egress.
- Runtimes and nodes per chain, and what runs on the VPS: [ADR-017](ADR-017-chain-runtimes-and-self-hosted-nodes.md).
