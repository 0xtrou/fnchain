# MEM-005 · Cloudflare data store limits

- Date: 2026-12-05 (developers.cloudflare.com).
- **D1:**
  - One writer per database; queries run one at a time (~1,000 q/s at 1 ms, ~10/s at 100 ms).
  - 10 GB per database, fixed; up to 1,000,000 databases per account on Paid.
  - 1,000 queries per invocation (a batch counts as 1); 100 bound parameters.
  - 30-day Time Travel.
  - Read replication (Sessions API, 6 regions, bookmarks) is still **beta** (since 2025-04-10).
- **Durable Objects (SQLite):**
  - New classes are SQLite-backed; 10 GB per object.
  - ~1,000 req/s soft limit per object; alarm handler ≤15 min.
  - 30-day PITR, but workers-rs has no PITR bookmark API. No read replicas.
- **KV:** 1 write/s per key; eventually consistent (60 s or more); no read-your-writes.
- **Queues:** 5,000 msg/s per queue; 128 KB per message; 14-day retention; at-least-once.
- **Rate Limiting binding:** per location and approximate (10 s or 60 s periods). Use a DO for exact per-account limits.
- **Analytics Engine:** 250 data points per invocation; samples at high volume; keeps 3 months. Dashboards only, never billing.
- **Hyperdrive:** caches reads for 60 s by default, and writes do not invalidate the cache. Usable from Rust via `tokio-postgres`.
- **Cache API** is per data center. Smart Placement is still beta.
- Related: ADR-014, ADR-015, ADR-016.
