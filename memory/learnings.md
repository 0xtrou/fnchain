# Learnings

Append-only. Format: `YYYY-MM-DD — fact (source or how measured)`.

- 2026-12-03 — Cloudflare Workers Paid limits: 128 MB memory, CPU up to 5 min (default 30 s), 1 s startup, 64 MiB Worker size, 10,000 subrequests by default. Containers up to 4 vCPU / 12 GiB / 20 GB disk; no GPU. Browser Run (formerly Browser Rendering) has screenshot and PDF quick actions. (Cloudflare docs)
- 2026-12-03 — Uniswap v4 hook addresses must match permission flags in the low 14 bits only; finding a salt for flags alone takes about 16k attempts on average (CPU-cheap). GPU is only needed when combined with leading zeros or vanity patterns.
- 2026-12-03 — Polar's official supported-countries page lists Vietnam for payouts (via Stripe Connect Express); Dodo Payments' payout support for Vietnam was not confirmed from its docs.
- 2026-12-03 — Node 22.6+ runs `.ts` scripts with `--experimental-strip-types` (types only; no enums or namespaces). Repo scripts rely on this, so no `tsx` dependency is needed.
- 2026-12-05 — `worker` crate 0.9.0 (2026-11-11), MSRV 1.91. Native: DO with SQLite `sql()` and alarms, D1 (+ Sessions API), KV, R2, Queues, service-binding `Fetcher`, `Ai`, Analytics Engine, `RateLimiter`, cron, Containers. Missing: Workflows (TS/Python only), Vectorize binding; Workers RPC is experimental. Never set `strip = true` (breaks wasm-bindgen). (crates.io, docs.rs, developers.cloudflare.com/workers/languages/rust)
- 2026-12-05 — Workers limits recheck: script size is now 64 MiB uncompressed with no compressed limit; subrequests 10,000 default, configurable to 10M. (developers.cloudflare.com/workers/platform/limits, mod 2026-11-25)
- 2026-12-05 — Durable Objects: new classes are SQLite-backed; 10 GB per object; soft limit ~1,000 req/s per object; alarm handler ≤15 min. D1: 10 GB per DB, 1,000 queries per invocation (batch = 1), 100 bound params. Rate Limiting binding is per-location and approximate (10 s or 60 s periods); use a DO for exact per-account limits. Analytics Engine: 250 data points per invocation, 3-month retention.
- 2026-12-05 — MCP spec 2026-07-28 is stateless (no `initialize`, no session id; `server/discover` required; Streamable HTTP; JSON Schema 2020-12 tool schemas; DCR deprecated in favour of Client ID Metadata Documents). Official Rust SDK `rmcp` 3.12 does not build for wasm32 (issue #379 closed as not planned). (modelcontextprotocol.io, github.com/modelcontextprotocol/rust-sdk)
- 2026-12-05 — Workers AI `@cf/baai/bge-m3` multilingual embeddings, $0.0118 per M tokens, callable via the Rust `Ai` binding. Vectorize ≤1536 dims, topK 50; no Rust binding.
- 2026-12-05 — `@opennextjs/cloudflare` 1.20.x supports Next 16 and latest Next 15 (Node runtime). schemars 1.2 emits JSON Schema 2020-12; utoipa 6 and aide 0.15 exist, schemars-1 compatibility unverified.
- 2026-12-05 — Agent onboarding patterns seen: Helius lets an agent create an account via MCP/CLI and get a key plus credits; Neon lets an agent provision and a person claim within 72 h; Stripe and Mintlify serve `llms.txt` and `.md` for every docs page.
- 2026-12-05 — MCP clients: Cursor is now **Grok Build** (xAI, announced 2026-11-30; `cursor://` deeplinks still work) and Windsurf is now **Devin Desktop**. ChatGPT custom MCP servers accept OAuth only (no API-key option). Claude needs callbacks `https://claude.ai/api/mcp/auth_callback` and `https://claude.com/api/mcp/auth_callback`, uses only the first `authorization_servers` entry, and times out discovery/DCR/token after 10 s. To serve every popular client, the AS needs both CIMD and DCR, PKCE S256, RFC 8707 `resource`, RFC 9207 `iss`, refresh rotation and loopback redirects on any port. Full matrix: `docs/design/agent-connect-oauth.md`.

## 2026-12-05 — Cloudflare data stores (from developers.cloudflare.com, read 2026-12-05)
- D1: one writer per database, queries run one at a time (~1,000 q/s at 1 ms, ~10/s at 100 ms); 10 GB per database (fixed); up to 1,000,000 databases per account on Paid; 30-day Time Travel. Read replication (Sessions API, 6 regions, bookmarks) is still **beta** (since 2025-04-10). workers-rs 0.9.0 has `with_session` and `get_bookmark`.
- Durable Objects (SQLite): 10 GB per object, ~1,000 req/s soft limit, 30-day PITR. No read replicas. workers-rs has no PITR bookmark API.
- KV: 1 write/s per key, eventual (60 s or more), no read-your-writes.
- Queues: 5,000 msg/s per queue, 128 KB per message, 14-day retention, at-least-once.
- Renamed and GA: Pipelines → **Basin Pipelines**, R2 Data Catalog → **Basin Catalog**, R2 SQL → **Basin SQL**. CLI is `wrangler basin`. Pipelines: 1 GB/s per stream; no workers-rs binding (use HTTP ingest).
- Analytics Engine samples at high volume and keeps 3 months: dashboards only, never billing.
- Hyperdrive caches reads for 60 s by default and writes do not invalidate the cache; usable from Rust via `tokio-postgres`.
- Cache API is per data center; Smart Placement is still beta.

## Reference: how seitrace-workspace meters API credits (read 2026-12-05)
NestJS + Postgres; studied as prior art for [ADR-0015](../docs/decisions/0015-usage-billing-from-raw-events.md).
- Price per call: `api_resource.credit_unit_cost`, one row per `path` + `method`, set by an admin in the DB.
- Admission (`ApiKeyStrategy`): not suspended, `package_expired_at` in the future, `used_credit_unit < total_credit_unit`. It does not check the cost of the call.
- Recording: an upstream proxy POSTs each call after the fact to `m2m/:apiKey/activity`. One Postgres row per call, with `credit_unit_cost` set to the resource cost on success and 0 on failure. No idempotency key, and the full `log` is stored.
- Aggregation: a repeat job every 5 s takes 1,000 unacknowledged rows (ORDER BY `created_at`). In one transaction it adds them to `used_credit_unit`, updates `api_stats` and marks the rows acknowledged.
- Grants: buying a package sets `total = credited_unit` and `used = 0`, or adds to `total`. There is no ledger of grants and spend.
- Weaknesses:
  - the job handles about 200 calls/s, so a backlog builds above that;
  - two workers would double-count;
  - a retried report is charged twice;
  - overspend is bounded only by the backlog, and the clamp at `total` hides it;
  - there is no audit trail of balance changes.
- Keep for Gumpbox:
  - the cost is copied into each event;
  - failed calls cost 0;
  - aggregation runs in batches;
  - per-key stats are a read model.

## Object storage mounts (2026-12-05)
- `rclone mount` (FUSE) cannot rewrite part of an object, so a small change re-uploads the whole file. `fsync` and locks are not real, and reads that miss the cache take 10–100+ ms.
- SQLite, Postgres, MDBX and RocksDB can be corrupted or become very slow on such a mount. Keep them on local disk and back them up to R2 (Litestream; WAL-G or pgBackRest). Use the mount only for files that are read often and rarely changed (`--vfs-cache-mode full`, `--vfs-cache-max-size`).
- JuiceFS (metadata in a database, data in chunks on S3) is closer to POSIX than rclone. It still does not replace local disk for a live database.

## Chain runtimes and nodes (checked 2026-12-05, details and URLs in ADR-0017)
- revm 43.0.3 (repo tag v120) is `no_std`. A minimal wasm32 build with `--no-default-features` is 564 KB; the default features pull in the C libraries c-kzg and blst. alloy 2.7.0. https://github.com/bluealloy/revm
- LiteSVM 0.18.3: the wasm32 build compiles (5.4 MB, needs getrandom js shims) but was not run. Mollusk 0.18.1 on agave 4.4.2 fails on 32-bit targets. The solana-sbpf JIT is x86_64 only. platform-tools v1.58 is 531 MB.
- TON: `@ton/sandbox` 0.45.0 ships the official emulator as Emscripten wasm (6.8 MB). tycho-vm 0.3.7 (Broxus) compiles for wasm, but its README notes differences from TVM; TON mainnet compatibility is unproven. Tycho is its own network.
- Sui: JSON-RPC has been off on Foundation mainnet nodes since late July 2026; use gRPC `SimulateTransaction`. The execution and indexer crates are git-only (mainnet-v1.85.2). The full node needs 128 GB RAM and 4 TB+.
- Bitcoin: `bitcoin` 0.32.102; `bitcoinconsensus` is in maintenance mode; `bitcoinkernel` 0.3.2 is experimental. Core v32.1 is about 750 GB full, about 7 GB pruned. electrs 0.12.1 index is about 10% of the chain.
- Nodes:
  - Reth v2.11.0: full 1.2 TB with 8 GB+ RAM; archive 2.8 TB with 16 GB+; Base 128 GB RAM.
  - Agave RPC: 512 GB RAM. Firedancer v26.11.1: 256 GB RAM, serves full RPC.
  - TON full: 1 TB.
  - None of these fits a 4-core / 8 GB VPS except Bitcoin.
- Yellowstone gRPC v17.0.3. Substreams covers ETH, Base, Solana, and Bitcoin (Pinax); not Sui or TON.
- The wasm builds above were made in this session's scratchpad (`cargo check` / release, opt-level z, LTO); they are not in the repo.
