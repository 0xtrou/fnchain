# Platform architecture: Workers per module, split write and read stores

- Status: proposal for owner review ([ADR-014](../../adrs/ADR-014-workers-per-module-and-split-data-stores.md))
- Date: 2026-12-05
- Cloudflare facts checked on 2026-12-05; sources in [`governance/memory/`](../../memory).

Owner direction (2026-12-05): every module is its own Worker. The database is the bottleneck, so separate the write stores (one for accounts, one for indexing) and separate the read path.

## 1. Why the database is the bottleneck

| Store | Hard limit | What breaks first |
|---|---|---|
| D1 | One writer per database; queries run one at a time. About 1,000 queries/s at 1 ms each, about 10/s at 100 ms. 10 GB per database. | Any hot counter or per-request write in one D1 database. |
| Durable Object (SQLite) | About 1,000 req/s per object (soft, not guaranteed). 10 GB per object. | One very busy account. |
| KV | 1 write/s per key; eventual consistency (60 s or more) | Counters, anything read right after a write |
| Queues | 5,000 messages/s per queue | One message per API call at high volume |

Design rule that follows: **the only per-request write is one append to the raw event log**. Billing is computed afterwards from that log (§3). D1 and the AccountDO only take low-rate writes: leases, per-minute settlements and batched projections.

## 2. Workers (one per module)

| Worker | Module | Public route | Writes to | Reads from |
|---|---|---|---|---|
| `gateway` | Auth by key, routing, validation, admission by lease, x402 | `api.` | Basin Pipelines `raw_events`, Analytics Engine, Queue `events-fallback` | KV `keys`, AccountDO (leases) |
| `mcp` | MCP server (stateless JSON-RPC) | `mcp.` | — (calls `gateway` through a service binding) | search index in bundle |
| `auth` | OAuth AS, agent grants, sessions | `auth.` | D1 `core` | D1 `core` |
| `account` | Hosts `AccountDO` (balance, leases, settlements, caps, agent daily limits) | none | DO SQLite | DO SQLite |
| `billing` | Plans, promotions, checkout, `pay_url`, Polar and USDC webhooks, invoices, draws (server-side rolls) | `billing.` (webhooks) | D1 `core`, AccountDO `grant` | D1 `core`, `packages/pricing` |
| `indexer` | Cron: crawls the raw log, dedupes, aggregates, settles billing, builds read models; daily reconciliation | none | AccountDO `settle`, D1 `read-*`, Iceberg billing tables | Basin SQL over `raw_events` |
| `read` | Read API for the dashboard (usage, logs, invoices, keys) | `app.` `/api/*` | — | D1 `read-*` (Sessions API), AccountDO `GET /state`, Analytics Engine SQL, Basin SQL |
| `jobs` | Async jobs: queue consumers and job state | none | `JobDO`, R2, Queue `jobs` | `JobDO` |
| `chain-evm`, `chain-solana`, `chain-ton`, `chain-sui`, `chain-bitcoin`, `util` | Pure functional APIs | none | — | RPC providers, bundle data |
| `web` | Next.js site and dashboard (OpenNext) | `YOUR_DOMAIN`, `app.` | — | `read`, `auth`, `billing` |
| `security` | Our own edge security ([ADR-033](../../adrs/ADR-033-own-edge-security-layer.md)): security event ingest, bans, settings and the ban snapshot. Admin routes are reached through the gateway at `/v1/admin/security/*` | none | D1 `core` (`security_*`), KV `keys` (`security:snapshot`) | D1 `core` |

- Code for each Worker lives in its domain package ([ADR-019](../../adrs/ADR-019-packages-by-domain.md)):
  - `gateway` → `packages/gateway`;
  - `auth` → `packages/identity`;
  - `account` and `billing` → `packages/billing`;
  - `indexer` and `read` → `packages/usage`;
  - `jobs` → `packages/jobs`;
  - `mcp` → `packages/agents`;
  - `chain-*` → `packages/<chain>`;
  - `util` → `packages/util`;
  - `web` → `packages/web`;
  - `security` → `packages/security`.
- There is no Cloudflare WAF ([DEC-052](../../decisions/DEC-052-own-edge-security-no-cloudflare-waf.md)). Every public Worker and the web middleware run the security guard first, before anything else:
  - it refuses banned addresses, fingerprints, accounts and emails;
  - it hides scanner probes behind a 404;
  - it limits bursts of sign-ins, OAuth, feedback and unknown keys per isolate.

  The guard reads the ban snapshot from KV and reports to `security`. It fails open (ADR-033).
- Chain Workers stay stateless and write nothing ([ADR-001](../../adrs/ADR-001-functional-apis-only.md)). They scale without touching any database.
- Workers talk through service bindings with `fetch` and the internal HMAC header (Phase 0 design §3). Only `gateway`, `mcp`, `auth`, `billing` (webhooks), `read` and `web` have public routes.
- Each Worker owns its stores: no two Workers write the same table. `core` is written only by `auth` and `billing`, and the read shards only by `indexer`.

```mermaid
flowchart LR
  C[Agent / client] --> GW[gateway]
  C --> MCP[mcp] --> GW
  H[Person / browser] --> WEB[web]
  WEB --> RD[read]
  WEB --> AU[auth]
  WEB --> BI[billing]
  GW --> CH[chain-* / util]
  GW --> JO[jobs]
  GW -- lease, about once per 10 s --> ADO[(AccountDO\nper account)]
  GW -- key lookup --> KV[(KV keys)]
  GW -- event --> AE[(Analytics Engine)]
  GW -- raw event, every request --> PL[(Basin Pipelines\nraw_events → Iceberg)]
  GW -. on failure .-> Q[[Queue events-fallback]] --> PL
  IX[indexer, every minute] -- crawl closed windows --> PL
  IX -- 1. ledger rows, idempotent --> LG[(D1 ledger\nshards, record)]
  IX -- 2. settle, idempotent --> ADO
  IX --> RS[(D1 read-00..63\nread models)]
  AU --> CORE[(D1 core)]
  BI --> CORE
  BI -- grant: ledger first --> LG
  BI -- grant --> ADO
  VPS[VPS indexers / jobs] -- Parquet --> R2[(R2 chain data)]
  RD --> RS
  RD --> ADO
  RD --> AE
  RD --> BS[(Basin SQL)]
```

## 3. Billing from raw events (owner decision, 2026-12-05)

Every request is written raw to an append-only log. Billing is never computed on the request path: the `indexer` crawls the raw log, deduplicates and aggregates it, and posts the totals. The request path writes nothing that serializes on one database or one object per call.

```mermaid
sequenceDiagram
  participant G as gateway (isolate)
  participant A as AccountDO
  participant P as Basin Pipelines raw_events
  participant F as Queue events-fallback
  participant I as indexer (cron, every minute)
  participant R as D1 read shards
  G->>A: lease(account) when the local lease is empty (about once per 10 s per isolate)
  A-->>G: lease_id, credits, expires_at (taken from the balance)
  G->>G: admit: auth (KV), local lease and rate bucket
  G->>G: call chain Worker, respond
  G->>P: raw event (ctx.wait_until, retry 3×)
  G-->>F: on failure: same event, same event_id
  F->>P: replay consumer
  I->>P: read closed windows (Basin SQL), COUNT DISTINCT event_id
  I->>A: settle(ref = usage:account:minute, credits, lease ids)  [idempotent]
  I->>R: upsert usage_minute, usage_day, call_log
  I->>P: usage_minute rows to the Iceberg billing table
```

### 3.1 Request path (gateway)
- **Admission without a per-request write.**
  - The gateway isolate holds a **lease** per account: a block of credits the AccountDO has already set aside from the balance. Leases are sized to about 2 s of the account's rate limit and last 10 s.
  - Admission checks the local lease and the local rate bucket in memory.
  - The isolate calls the AccountDO only to get a new lease. That is about one call per isolate per 10 s, not one per request.
- **Hard limits stay exact.** The DO never leases more than the balance plus the remaining cap, so the cap can never be overspent. The cost is that an account near zero may be refused a little early while leases are out. Unused lease credits return at settlement.
- **Raw event for every request,** including failures and rejections. Fields:
  - `event_id` (UUIDv7 = `X-Request-Id`) and `ts`;
  - `account_id`, `key_id` or `agent_grant_id`, `api_id`, `tier`, `status`;
  - `credits_list` (the tier price at request time) and `pricing_version`;
  - `lease_id`, `channel`, `colo`, `latency_ms`.

  No payloads (NFR-SEC-5).
- **No lost events.**
  1. The event is sent in `ctx.wait_until` with 3 retries.
  2. If those fail, the same event (same `event_id`) goes to Queue `events-fallback`, and a consumer replays it into Pipelines.
  3. If both fail, the event goes to Workers Logs and raises the `events_lost` alert.

  Duplicates from retries are expected and removed at aggregation.
- `X-Credits-Remaining` is computed from the lease. It is documented as approximate.

### 3.2 Raw log
- Basin Pipelines stream `raw_events` → Iceberg table in Basin Catalog, partitioned by `event_hour`.
- Pipelines ingest is 1 GB/s per stream, about 200,000 events/s at 5 KB. Pipelines claims exactly-once delivery to storage; we dedupe anyway.
- The raw log is permanent and is the **source of truth for usage billing**.
- Analytics Engine also gets each event, for live dashboards only (it samples).

### 3.3 Indexer: crawl and aggregate
- **Window:** 1 minute by event time. A window closes at `now − 5 min` (allowed lateness).
- **Every minute,** for each newly closed window:
  1. Run `SELECT account_id, api_id, key_id, COUNT(DISTINCT event_id), … GROUP BY …` on successful (2xx) events only; failed calls cost nothing (FR-CR-2).
  2. Apply pricing in `packages/usage/core::metering` with the event's `pricing_version`. That covers benefit effects (FR-CR-9) and free calls. The result is deterministic: rerunning a window gives the same numbers.
- **Settle:** `POST /settle` to each AccountDO with `ref = usage:{account}:{minute}`. It is idempotent: replays and reruns are no-ops. The DO charges the actual credits and closes the leases used in that window, returning what was not spent.
- **Ledger (ADR-016):** when an hour closes, `indexer` sums that hour's `usage_minute` rows. It writes one usage row per account to D1 `ledger`, with `ref = usage:{account}:{hour}`, then tells the AccountDO the hour is committed. Order: D1 first, then the DO.
- **Write read models:** to the D1 read shards and the Iceberg `usage_minute` billing table. Usage reports are computed from `usage_minute`; nothing is billed from usage, since plans and top-ups are prepaid (FR-CR-6, DEC-050).
- **Daily reconciliation:**
  - Recompute each closed day from the raw log (`COUNT DISTINCT` over the whole day).
  - Post any difference as an adjustment, `ref = adj:{account}:{day}:{run}`.
  - This catches events later than 5 min and any bug in the minute job.
- **Throughput:** at 5,000 req/s a window has about 300,000 events. Settlement is about one DO call per active account per minute, and about one read-shard batch per account per minute.

### 3.4 What stays in the AccountDO
The AccountDO is a cache that can be rebuilt (ADR-016). It is not the system of record.
- Live balance buckets, leases, per-minute settlements since the last committed hour, and caps.
- Agent daily limits: a per-agent lease, charged the same way.
- Idempotency refs.

It no longer takes per-request calls, so the ~1,000 req/s per-object limit stops mattering. Even a 1,000 rps account costs about 10 lease calls/s.

**Rebuild:** if an AccountDO is lost, its balance is the sum of the D1 ledger plus `usage_minute` since the last committed hour. Open leases are dropped; the calls they admitted are still billed from the raw log. The daily reconciliation compares every active AccountDO with its ledger.

### 3.5 D1: system of record for user and transactional data (ADR-016)
- **`core`**: global, low-rate data: `account`, `api_key`, `subscription`, `agent_grant`, `order`, `invoice`, `promotion_redemption`.
- **`ledger`**: `credit_ledger` (id, account_id, delta, reason, ref UNIQUE, created_at). Reasons: grant, topup, refund, gacha, usage, adjustment (no `overage`, DEC-050).
  - It has its own 64-logical-shard map, `hash(account_id) mod 64`, separate from the read shards; at launch all shards are on 1 physical database.
  - Writes:
    - `billing` writes grants, top-ups and gacha rewards when they happen;
    - `indexer` writes one usage row per account per hour, plus adjustments.
  - Hourly usage rows older than 13 months are compacted into monthly rows; minute detail stays in Iceberg.
- **Backups:** D1 Time Travel, plus a daily export of `core` and `ledger` to R2.

## 4. Write store B: indexing

| Stream | Producer | Store |
|---|---|---|
| `raw_events`, one per request | `gateway` | Basin Pipelines → Iceberg (permanent, billing source of truth) |
| Live metrics | `gateway` | Analytics Engine (sampled, 3 months, never billing) |
| `usage_minute`, `usage_day`, adjustments | `indexer` | Iceberg billing tables + D1 read shards |
| Job lifecycle | `jobs` | `JobDO` per job; raw job events to `raw_events` |

- **Basin Pipelines has no typed binding in workers-rs** (checked 2026-12-05). The gateway still calls the native binding from Rust:
  - read it from `env` as a `JsValue`, and call its `send()` through a small `wasm-bindgen` extern;
  - this is a spike in Phase 0.

  If the spike fails, Rust posts to the HTTP ingest endpoint instead. No TypeScript Worker is planned.
- **Basin SQL limits are not verified yet** (its limits page was missing on 2026-12-05). If it cannot aggregate a window within a minute, the fallback transport is sharded Queues `events-0..7`: the indexer aggregates batches in memory and writes the raw rows to R2 itself.

### 4.1 Chain data on R2 (ADR-016)
- Write-once chain data lives in R2 as Parquet, partitioned `chain={chain}/dataset={name}/date={yyyy-mm-dd}/`. R2 has no egress fees.
  - Examples: exported logs, decoded events, snapshots, backtest inputs, job results.
- Producers:
  - VPS indexers and `jobs` write to local disk first, then publish finished files to R2.
  - Queries run with DuckDB on the VPS or with Basin SQL.
- **VPS rules:**
  - Working databases stay on the VPS's local disk, with continuous backup to R2: Litestream for SQLite, WAL-G or pgBackRest for Postgres.
  - `rclone mount` (`--vfs-cache-mode full`, with a cache size limit) only holds files that are read often and rarely changed. Database files never go on it.
- User and transactional data is never stored only on R2 or the VPS.

## 5. Read path

Every read source is chosen by how fresh the data must be.

| Read | Source | Freshness | Why |
|---|---|---|---|
| API key → account, plan snapshot (gateway, every request) | KV `keys` (60 s cache) | 60 s; revoke is checked again in AccountDO | Edge-local, no DB hit |
| Live balance, today's spend per agent | AccountDO `GET /state` | exact | Single source of truth |
| Usage charts, logs, per-key and per-API breakdowns | D1 **read shards** `read-00`…`read-63`, written by `indexer` | ~6 min (window + lateness); live view from Analytics Engine | Pre-aggregated read models, CQRS |
| Keys, subscription, invoices | D1 `core` through the **Sessions API** (read replicas, 6 regions) with a bookmark cookie | read-your-writes | Near the user; primary stays free for writes |
| Last 90 days, live ops dashboard | Analytics Engine SQL API | seconds, sampled | Cheap and fast |
| Long-range history, exports, audits | Basin SQL over Iceberg | minutes | Unlimited history |
| Docs, catalog, `openapi.json`, `llms.txt` | Static assets + Cache API | build time | No DB |

**Read shards.** There are 64 logical shards: `shard = hash(account_id) mod 64`. A config table maps logical shards to physical D1 databases. At launch the 64 logical shards map to 4 databases; when a database gets busy, its logical shards move to new databases without rehashing any account. Each database stays far below its single-writer limit, because `indexer` writes batches (one batch per account per minute) and the dashboard reads go to replicas.

Tables in each shard: `usage_minute` (7 days), `usage_day` (forever), `call_log` (last 1,000 calls per key, trimmed), `job_index`.

## 6. Capacity at a glance

Assume 5,000 API calls/s at peak and 20,000 active accounts.

| Store | Load | Limit | Headroom |
|---|---|---|---|
| AccountDO | Leases: about 1 call per isolate per account per 10 s. Settlements: 1 per account per minute. | ~1,000 req/s per object | Very large; no per-request calls |
| Basin Pipelines `raw_events` | 5,000 events/s (~2–5 MB/s) | 1 GB/s per stream | Very large |
| Indexer window query | ~300,000 events per minute | Basin SQL limits not verified | Unknown until load-tested; Queue fallback ready |
| D1 read shards (4 databases) | ~85 batch writes/s each (20,000 accounts / 60 s / 4) + reads on replicas | ~1,000 q/s per database | >10× |
| D1 `core` writes | < 50/s | ~1,000/s | 20× |
| D1 `ledger` (1 database at launch) | 20,000 usage rows per hour (~6/s, batched) + grants | ~1,000 q/s; 10 GB | Writes >100×; size: compact after 13 months, add databases by shard map |
| KV | Reads only on the hot path | Unlimited reads | — |

## 7. What changes in the Phase 0 design

- `credit_ledger` moves from D1 `core` to the sharded D1 `ledger` (ADR-016), with one usage row per account per hour. Usage comes from the raw event log through the indexer (ADR-015). The AccountDO keeps the live balance, leases and settlements as a cache that can be rebuilt, and no longer takes `reserve`/`commit` per request.
- New Workers: `billing`, `indexer`, `read` (Phase 0 can ship `read` inside `web`'s server routes and split it later).
- Phase 0 ships with one physical read database (all 64 logical shards on it) and the shard map in place, so later splits are a config change.
- Analytics Engine stays for dashboards only.

## 8. Risks and open items

| ID | Item | Plan |
|---|---|---|
| R-6 | D1 read replication is still beta | Dashboard reads work without it (primary only); turn it on when GA |
| R-7 | No typed Basin Pipelines binding in workers-rs | Call the binding through a `wasm-bindgen` extern (Phase 0 spike); fallback: HTTP ingest from Rust |
| R-8 | No DO point-in-time-restore API in workers-rs | Resolved by ADR-016: the AccountDO is rebuilt from the D1 ledger |
| R-9 | Leases and delayed settlement move correctness into the gateway and the indexer | Property tests: leases never exceed the balance plus the cap; settlement is idempotent; recomputing a window gives the same result; the daily reconciliation diff is 0 in a soak test |
| R-11 | A raw event is lost (Pipelines and the fallback Queue both fail) | The call goes unbilled, which errs toward the customer. `events_lost` alert. Target < 0.001% |
| R-12 | Settlement writes two stores (D1 ledger, then AccountDO) | Unique `ref` in both; D1 first; the daily reconciliation compares each DO with its ledger |
| R-13 | The security guard counts per isolate and fails open, so a flood spread across many isolates or locations is not stopped by it | Cloudflare's network DDoS protection stays on (it is not the WAF). Watch events in Odoo show the pattern, and bans reach every location in about two minutes (MEM-029) |
| R-10 | Hyperdrive + Postgres not used | Revisit only if one dataset must exceed 10 GB with joins or search |
