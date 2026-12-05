# Platform architecture: Workers per module, split write and read stores

- Status: proposal for owner review ([ADR-0014](../decisions/0014-workers-per-module-and-split-data-stores.md))
- Date: 2026-12-05
- Cloudflare facts checked on 2026-12-05; sources in [`memory/learnings.md`](../../memory/learnings.md).

Owner direction (2026-12-05): every module is its own Worker. The database is the bottleneck, so separate the write stores (one for accounts, one for indexing) and separate the read path.

## 1. Why the database is the bottleneck

| Store | Hard limit | What breaks first |
|---|---|---|
| D1 | One writer per database; queries run one at a time. About 1,000 queries/s at 1 ms each, about 10/s at 100 ms. 10 GB per database. | Any hot counter or per-request write in one D1 database. |
| Durable Object (SQLite) | About 1,000 req/s per object (soft, not guaranteed). 10 GB per object. | One very busy account. |
| KV | 1 write/s per key; eventual consistency (60 s or more) | Counters, anything read right after a write |
| Queues | 5,000 messages/s per queue | One message per API call at high volume |

Design rule that follows: **no per-request write ever touches D1**. Per-request writes go to a per-account Durable Object (spread across many objects) or to an append-only stream (Basin Pipelines, Analytics Engine). D1 only takes low-rate writes and batched projections.

## 2. Workers (one per module)

| Worker | Module | Public route | Writes to | Reads from |
|---|---|---|---|---|
| `gateway` | Auth by key, routing, validation, metering, x402 | `api.` | AccountDO (reserve/commit), Analytics Engine, Basin Pipelines `events` | KV `keys`, AccountDO |
| `mcp` | MCP server (stateless JSON-RPC) | `mcp.` | — (calls `gateway` through a service binding) | search index in bundle |
| `auth` | OAuth AS, agent grants, sessions | `auth.` | D1 `core` | D1 `core` |
| `account` | Hosts `AccountDO` (balance, reservations, rate limits, agent daily limits, ledger) | none | DO SQLite, Queue `ledger` | DO SQLite |
| `billing` | Plans, promotions, checkout, `pay_url`, Polar and USDC webhooks, invoices, draws (server-side rolls) | `billing.` (webhooks) | D1 `core`, AccountDO `grant` | D1 `core`, `config/pricing` |
| `indexer` | Queue consumer: builds read models and the permanent ledger copy | none | D1 `read-*`, Basin Pipelines `ledger` | Queue `ledger` |
| `read` | Read API for the dashboard (usage, logs, invoices, keys) | `app.` `/api/*` | — | D1 `read-*` (Sessions API), AccountDO `GET /state`, Analytics Engine SQL, Basin SQL |
| `jobs` | Async jobs: queue consumers and job state | none | `JobDO`, R2, Queue `jobs` | `JobDO` |
| `chain-evm`, `chain-solana`, `chain-ton`, `chain-sui`, `chain-bitcoin`, `util` | Pure functional APIs | none | — | RPC providers, bundle data |
| `web` | Next.js site and dashboard (OpenNext) | `gumpbox.com`, `app.` | — | `read`, `auth`, `billing` |

- Chain Workers stay stateless and write nothing ([ADR-0001](../decisions/0001-functional-apis-only.md)). They scale without touching any database.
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
  GW -- reserve / commit --> ADO[(AccountDO\nper account)]
  GW -- key lookup --> KV[(KV keys)]
  GW -- event --> AE[(Analytics Engine)]
  GW -- event --> PL[(Basin Pipelines\nevents → Iceberg)]
  ADO -- aggregates every 10 s --> Q[[Queue ledger]]
  Q --> IX[indexer]
  IX --> RS[(D1 read-00..63\nread models)]
  IX --> PL2[(Basin Pipelines\nledger → Iceberg)]
  AU --> CORE[(D1 core)]
  BI --> CORE
  BI -- grant --> ADO
  RD --> RS
  RD --> ADO
  RD --> AE
  RD --> BS[(Basin SQL)]
```

## 3. Write store A: accounts

Strongly consistent, small, hot.

**AccountDO** (one SQLite Durable Object per account) is the only writer of money-like state. It holds:
- the balance buckets and reservations (Phase 0 design §4);
- rate-limit windows and per-agent daily spend;
- idempotency keys for grants;
- the **authoritative credit ledger**, aggregated per `(api_id, key_id, minute)`. This moves `credit_ledger` out of D1 (it is a per-request-rate table).

Hot accounts (above about 500 req/s) use **credit leases**: the DO hands a gateway isolate a block of credits (for example 100 calls' worth), and the isolate settles in batches. That cuts DO calls by up to 100× for that account (risk R-1). Load-test this before Phase 1 ends.

**D1 `core`** holds global data with low write rates: `account`, `api_key`, `subscription`, `agent_grant`, `order`, `invoice`, `promotion_redemption`. Expected writes are well under 50/s even at 100k accounts (sign-ups, key changes, renewals, webhooks). Size stays far below 10 GB.

Recovery: DO SQLite and D1 both have 30-day point-in-time recovery. workers-rs has no DO restore API, so a restore runs through a small TypeScript admin script.

## 4. Write store B: indexing

Append-only, high volume, never read on the request path.

| Stream | Producer | Rate | Store |
|---|---|---|---|
| `events`: one row per API call (request id, account, key, api, tier, status, credits, latency, channel, colo; no payloads) | `gateway`, in `ctx.wait_until` | per request | Basin Pipelines → Iceberg table in Basin Catalog |
| Live metrics, same fields | `gateway` | per request | Analytics Engine (sampled, 3 months; dashboards only, never billing) |
| `ledger`: aggregated usage plus grants, refunds and top-ups | AccountDO alarm → Queue `ledger` → `indexer` | about 1 message per active account per 10 s | Basin Pipelines → Iceberg (permanent, exact) |
| `jobs`: job lifecycle | `jobs` | per job | `JobDO` per job; finished jobs to Iceberg |

Notes:
- **Basin Pipelines has no workers-rs binding** (checked 2026-12-05). The Rust Workers call its HTTP ingest endpoint and batch where possible. If that subrequest adds too much cost, a thin TypeScript ingest Worker with the native binding is the fallback. It is infrastructure glue, so it needs the owner's OK under ADR-0005.
- Queue volume stays far below 5,000 messages/s, because the DO sends aggregates, not one message per call.
- The **search index** for the API catalog is built at build time and shipped in the bundle (Phase 0 design §7). It needs no database.

## 5. Read path

Every read source is chosen by how fresh the data must be.

| Read | Source | Freshness | Why |
|---|---|---|---|
| API key → account, plan snapshot (gateway, every request) | KV `keys` (60 s cache) | 60 s; revoke is checked again in AccountDO | Edge-local, no DB hit |
| Live balance, today's spend per agent | AccountDO `GET /state` | exact | Single source of truth |
| Usage charts, logs, per-key and per-API breakdowns | D1 **read shards** `read-00`…`read-63`, written by `indexer` | ~10–20 s | Pre-aggregated read models, CQRS |
| Keys, subscription, invoices | D1 `core` through the **Sessions API** (read replicas, 6 regions) with a bookmark cookie | read-your-writes | Near the user; primary stays free for writes |
| Last 90 days, live ops dashboard | Analytics Engine SQL API | seconds, sampled | Cheap and fast |
| Long-range history, exports, audits | Basin SQL over Iceberg | minutes | Unlimited history |
| Docs, catalog, `openapi.json`, `llms.txt` | Static assets + Cache API | build time | No DB |

**Read shards.** There are 64 logical shards: `shard = hash(account_id) mod 64`. A config table maps logical shards to physical D1 databases. At launch the 64 logical shards map to 4 databases; when a database gets busy, its logical shards move to new databases without rehashing any account. Each database stays far below its single-writer limit, because `indexer` writes batches (one batch per account per 10 s) and the dashboard reads go to replicas.

Tables in each shard: `usage_minute` (7 days), `usage_day` (forever), `call_log` (last 1,000 calls per key, trimmed), `job_index`.

## 6. Capacity at a glance

Assume 5,000 API calls/s at peak and 20,000 active accounts.

| Store | Load | Limit | Headroom |
|---|---|---|---|
| AccountDO | 2 calls per API call, spread over accounts; busiest account 1,000 rps → about 20 DO calls/s with leases | ~1,000 req/s per object | Large, with leases |
| D1 `core` writes | < 50/s | ~1,000/s | 20× |
| Queue `ledger` | 20,000 / 10 s = 2,000 msg/s | 5,000/s per queue | 2.5×; split to `ledger-0..3` if needed |
| D1 read shards (4 databases) | 500 batch writes/s each + dashboard reads (replicas) | ~1,000 q/s per database | 2×; split to 8 or 16 databases by config |
| Basin Pipelines `events` | 5,000 rows/s (~2 MB/s) | 1 GB/s per stream | very large |
| KV | reads only on the hot path | unlimited reads | — |

## 7. What changes in the Phase 0 design

- `credit_ledger` leaves D1 `core`; the AccountDO ledger is authoritative and the Iceberg `ledger` table is the permanent copy.
- New Workers: `billing`, `indexer`, `read` (Phase 0 can ship `read` inside `web`'s server routes and split it later).
- Phase 0 ships with one physical read database (all 64 logical shards on it) and the shard map in place, so later splits are a config change.
- Analytics Engine stays for dashboards only.

## 8. Risks and open items

| ID | Item | Plan |
|---|---|---|
| R-6 | D1 read replication is still beta | Dashboard reads work without it (primary only); turn it on when GA |
| R-7 | No Basin Pipelines binding in workers-rs | HTTP ingest from Rust; TS ingest Worker only with owner OK |
| R-8 | No DO point-in-time-restore API in workers-rs | TypeScript admin script for restores |
| R-9 | Lease design moves some correctness into the gateway | Property tests: total credits charged never exceed the balance plus the cap; leases expire and settle |
| R-10 | Hyperdrive + Postgres not used | Revisit only if one dataset must exceed 10 GB with joins or search |
