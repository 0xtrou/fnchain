# Phase 0 technical design (foundation + agent path)

- Status: Draft for implementation · 2026-12-05
- Implements: SRS §7 Phase 0, plus the agent path pulled into Phase 1 by [ADR-012](../../adrs/ADR-012-agent-first-mcp-and-llm-search.md)
- Versions and limits below were checked on 2026-12-05 (sources in `governance/memory/`). Re-check before relying on them.

**Exit criteria (Phase 0):** a test key calls a stub API through the gateway; credits are debited atomically and appear in the ledger; the same stub is callable from an MCP client through `search_apis` → `call_api`; the dashboard shows the call within one minute; CI is green.

---

## 1. Toolchain

| Item | Choice |
|---|---|
| Rust | stable ≥ 1.91, edition 2024, target `wasm32-unknown-unknown` |
| Workers SDK | `worker` 0.9.x (features: `d1`, `queue`), built with `worker-build` |
| Schemas | `serde`, `schemars` 1.x (JSON Schema 2020-12, which MCP tool schemas also use) |
| OpenAPI | our own small emitter in `packages/shared/core/openapi.rs` that wraps the `schemars` output into OpenAPI 3.1 (no `utoipa`/`aide`: one schema source for HTTP, MCP and SDK) |
| Errors | `thiserror` in crates; one `ApiError` at the Worker edge |
| Hashing | `sha2`, `hmac`; randomness `getrandom` with the wasm feature |
| Frontend | Next.js 16 (App Router) + `@opennextjs/cloudflare` 1.20.x, Node runtime |
| Tooling | bun 1.4.4 (workspace, runs TypeScript directly), `wrangler` ≥ 4.157 |

Release profile for every Worker crate: `lto = true`, `codegen-units = 1`, `opt-level = "z"`, `panic = "abort"`. Do **not** set `strip = true` (breaks wasm-bindgen). CI records each Worker's `.wasm` size (NFR-PERF-2); budget 3 MB per chain Worker, 2 MB for the gateway.

## 2. Repository layout created in Phase 0

```
Cargo.toml                          workspace: packages/*/core, packages/*/workers/*, packages/*/containers/*, packages/shared/*
rust-toolchain.toml                 channel = "stable", targets = ["wasm32-unknown-unknown"]
package.json                        bun workspace: packages/* (Rust-only folders have no package.json)
packages/shared/core/               ApiError, ids, money, catalog + pricing loaders, schema → OpenAPI
packages/shared/rpc/                multi-provider RPC client
packages/gateway/core/              routing table, key parsing, rate math (native-testable)
packages/gateway/workers/gateway/   HTTP edge
packages/identity/core/             key generation and hashing
packages/identity/migrations/       D1 core: account, api_key, agent_grant
packages/billing/core/              lease and settlement math
packages/billing/workers/account/   AccountDO (SQLite-backed)
packages/billing/migrations/        D1 ledger; D1 core: subscription, order, invoice
packages/usage/core/                metering: pricing applied to aggregated usage
packages/util/workers/util/         stub API `util.echo` (removed after Phase 1)
packages/agents/core/               search (BM25 + embeddings)
packages/agents/workers/mcp/        MCP server (stateless Streamable HTTP)
packages/agents/scripts/build-search-index.ts   embeddings for search (§7)
packages/web/                       Next.js: site, docs, dashboard
packages/sdk-ts/                    generated later (Phase 1); scripts/gen-openapi.ts writes packages/web/public/openapi.json
```

Every domain folder has a `README.md` that lists what it owns: APIs, stores, Workers, alerts, how to debug it ([ADR-019](../../adrs/ADR-019-packages-by-domain.md)).

`core/` crates and `packages/shared/*` never depend on `worker`; only `workers/*` crates do. That keeps all logic testable with plain `cargo test`.

## 3. Request lifecycle (gateway)

```mermaid
sequenceDiagram
  participant C as Client / agent
  participant G as Gateway Worker
  participant K as KV (key cache)
  participant A as AccountDO
  participant W as Chain Worker
  participant AE as Analytics Engine
  C->>G: POST /v1/... (Bearer snapfzz_live_...)
  G->>G: request_id, body ≤ 1 MB, route lookup (catalog)
  G->>K: key hash → account_id, mode, plan (cache 60 s)
  G->>G: validate input (JSON Schema) → 400 invalid_input
  G->>A: reserve(api_id, credits, rps)  [one fetch]
  A-->>G: ok + reservation_id | 429 rate_limited | 402 insufficient_credits
  G->>W: service binding fetch (same body, X-Request-Id)
  W-->>G: 2xx JSON | error
  G->>A: commit(reservation_id) on 2xx, release otherwise  [ctx.wait_until]
  G->>AE: usage event  [ctx.wait_until]
  G-->>C: response + X-Request-Id, X-Credits-Used, X-Credits-Remaining
```

Rules:
- **Routing table** is generated at build time from `apis.json`: `(method, path pattern) → (api_id, worker binding, credit_tier, runtime)`. Unknown route → `404 not_found`. `{chain}` routes (e.g. `multi.tx.build`) dispatch on the path segment.
- **Service bindings use fetch**, not Workers RPC (experimental in `workers-rs`). Internal requests carry `X-Snapfzz-Internal: <hmac>` so chain Workers reject direct calls; chain Workers have no public route.
- **Credits charged = tier credits** from `credit-tiers.json`, after benefit effects (FR-CR-9) computed in `packages/usage/core::metering`. Free calls (search, docs, `GET /v1/jobs/*`) skip the DO.
- `X-Credits-Remaining` comes from the DO reply to `reserve` minus the charge (no second round trip).
- **Commit/release is fire-and-forget** after the response. If it never arrives, the reservation expires after 60 s and is released by the DO alarm, so a lost commit under-charges rather than over-charges (FR-CR-2).

## 4. Account Durable Object

One SQLite-backed DO per account (`idFromName(account_id)`). It is the only writer of balances (FR-CR-3).

### 4.1 Storage (DO SQLite)
```sql
CREATE TABLE balance (id INTEGER PRIMARY KEY CHECK (id = 1),
  period_start TEXT NOT NULL, monthly INTEGER NOT NULL,  -- plan credits left this period
  bonus INTEGER NOT NULL,                                -- gacha + rollover, used after monthly
  prepaid INTEGER NOT NULL);                             -- top-ups, never expire, used last; no overage (DEC-050)
CREATE TABLE reservation (id TEXT PRIMARY KEY, credits INTEGER NOT NULL,
  api_id TEXT NOT NULL, key_id TEXT NOT NULL, expires_at INTEGER NOT NULL);
CREATE TABLE ledger_outbox (seq INTEGER PRIMARY KEY AUTOINCREMENT, entry TEXT NOT NULL); -- JSON rows to flush to D1
CREATE TABLE settings (k TEXT PRIMARY KEY, v TEXT NOT NULL);  -- plan id, rps, active benefits, cached from D1
```
All money-like values are `INTEGER` credits (rule 6).

### 4.2 Protocol (internal HTTP on the DO stub)
| Call | Effect |
|---|---|
| `POST /reserve {api_id, key_id, credits}` | Rate check (token bucket, `rps` from settings, burst = 2 × rps, in memory). Spend order monthly → bonus → prepaid; if they do not cover the call it fails with `insufficient_credits` (no overage, DEC-050). Writes a `reservation` row. Returns `{reservation_id, remaining}` or an error code. |
| `POST /commit {reservation_id, latency_ms, status}` | Deletes the reservation, appends a `usage` ledger row to `ledger_outbox`. |
| `POST /release {reservation_id}` | Returns the credits, deletes the reservation. |
| `POST /grant {delta, reason, ref}` | Plan renewal, gacha, top-up, refund, admin grant. Idempotent on `ref`. |
| `POST /settings {...}` | Plan/benefit/cap change pushed by billing. |
| `GET /state` | Balance and cap for the dashboard. |

- Rate limiting lives in the DO (exact per account). The Workers Rate Limiting binding is only a coarse per-IP shield on unauthenticated paths (it is per-location and approximate).
- **Alarm every 10 s while dirty:** expire reservations, flush `ledger_outbox` to D1 in one `batch()` (aggregated: one ledger row per `(api_id, key_id, minute)` with summed credits and count, to keep D1 writes low), delete flushed rows.
- Throughput ceiling is ~1,000 req/s per DO (Cloudflare guidance). MAX plan's 1,000 rps sits at that edge: Phase 1 adds **sharded reservations** for accounts above 500 rps (the DO hands each gateway isolate a lease of N credits, refilled on demand). Track as risk R-1.

## 5. D1 schema (control plane)

> Superseded in part by [`architecture.md`](architecture.md) (ADR-014, Proposed): `credit_ledger` moves out of D1 into the AccountDO ledger and an Iceberg copy; read models live in D1 read shards.

D1 holds accounts, keys, subscriptions and the durable ledger. Hot balances stay in the DO. Use the D1 Sessions API for dashboard reads after writes.

```sql
-- packages/identity/migrations/0001_init.sql (identity tables; billing tables in packages/billing/migrations/)
CREATE TABLE account (id TEXT PRIMARY KEY, email TEXT UNIQUE NOT NULL, name TEXT,
  country TEXT, status TEXT NOT NULL DEFAULT 'active', created_at TEXT NOT NULL);
CREATE TABLE api_key (id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES account(id),
  name TEXT NOT NULL, prefix TEXT NOT NULL, hash BLOB NOT NULL UNIQUE, mode TEXT NOT NULL CHECK (mode IN ('live','test')),
  created_at TEXT NOT NULL, last_used_at TEXT, revoked_at TEXT);
CREATE TABLE subscription (account_id TEXT PRIMARY KEY REFERENCES account(id), plan_id TEXT NOT NULL,
  billing TEXT NOT NULL CHECK (billing IN ('month','year')), period_start TEXT NOT NULL, period_end TEXT NOT NULL,
  status TEXT NOT NULL, cap_usd_cents INTEGER, provider TEXT, provider_ref TEXT);
CREATE TABLE credit_ledger (id INTEGER PRIMARY KEY AUTOINCREMENT, account_id TEXT NOT NULL,
  delta INTEGER NOT NULL, reason TEXT NOT NULL CHECK (reason IN ('grant','usage','gacha','refund','topup','overage','admin'))  -- 'overage' is no longer written (DEC-050),
  api_id TEXT, key_id TEXT, calls INTEGER NOT NULL DEFAULT 1, ref TEXT, created_at TEXT NOT NULL);
CREATE UNIQUE INDEX credit_ledger_ref ON credit_ledger(account_id, ref) WHERE ref IS NOT NULL;
CREATE INDEX credit_ledger_account_time ON credit_ledger(account_id, created_at);
```
Benefit, gacha, job, quote and webhook tables from SRS §6 arrive with their phases.

## 6. Auth

- **Key format:** `snapfzz_live_` / `snapfzz_test_` + 32 random bytes base62 (43 chars). Shown once.
- **Stored:** `hash = HMAC-SHA256(pepper, full_key)`; pepper in Secrets Store. Lookup by hash (unique index). `prefix` = first 12 chars for display.
- **KV cache** `key:<hash hex> → {account_id, key_id, mode, revoked}` for 60 s; revoke writes the KV entry immediately.
- `snapfzz_test_` keys hit the same APIs but debit a separate test balance with a fixed monthly grant (no billing).
- **Dashboard auth:** decided by Q-5; Phase 0 ships email magic link only (Next.js server actions + D1 session table, HTTP-only cookie).

## 7. Search ("search with LLM") — built in Phase 0, used by MCP and the site

- **Index build** (`packages/agents/scripts/build-search-index.ts`, CI): for each API, a document = `id + name_en + summary_en + tags + example_intents + chain + group`. Calls Workers AI `@cf/baai/bge-m3` over REST once per catalog change; writes `packages/agents/core/search/index.bin` (BM25 postings + f32 vectors, 99 × 1024 ≈ 400 KB). Committed artifact, checked by `bun run search:check` like the catalog README.
- **Query** (`packages/agents/core::search`, pure Rust): BM25 score + cosine score on the query embedding, fused with reciprocal-rank fusion; filters by chain/tier; returns top k with a one-line reason.
- **Query embedding** via the `Ai` binding in the gateway/MCP Worker. Timeout 300 ms → fall back to BM25 only.
- **Endpoints:** `GET /v1/search?q=&chain=&limit=` (free, keyless allowed, rate-limited) and MCP `list_resources(query)` (ADR-022).
- **Quality gate:** `packages/agents/core/search/tests/intents.json` — 100+ `{query, expected_api}` pairs (English, plus some Vietnamese); CI asserts top-3 hit rate ≥ 90%.
- No LLM generation in the request path: search is embeddings + BM25 only, so it stays cheap and deterministic.

## 8. MCP server (`packages/agents/workers/mcp`)

- **Transport:** MCP 2026-07-28 stateless Streamable HTTP at `POST /mcp`. JSON-RPC 2.0 by hand (`serde`). Implement `initialize`, `tools/list`, `tools/call`; reply with plain JSON (no SSE needed for sync tools).
- **Tools:** exactly four, per [ADR-022](../../adrs/ADR-022-mcp-four-discovery-tools.md): `list_resources`, `list_resource_actions`, `get_resource_action_schema`, `invoke_resource_action`. Data from `packages/docs/generated/mcp.json` (generated from code, ADR-020).
- **Calls go through the gateway** by service binding with the caller's credentials, so metering, limits and errors are identical to HTTP.
- **Auth:** API key (`Authorization: Bearer snapfzz_...`) from day one; OAuth with CIMD + DCR, per-agent grants and daily limits as specified in [`agent-connect-oauth.md`](agent-connect-oauth.md). Where the authorization server runs is open question Q-11 (recommendation: Rust Worker `packages/identity/workers/auth`).
- Tool results: `structuredContent` = the API JSON; `content[0].text` = the `summary` line, so the agent's context stays small.

## 9. Errors

FR-GW-5 shape, extended per ADR-012:
```json
{ "error": { "code": "insufficient_credits", "message": "This call needs 5 credits; 2 remain.",
  "fix": "Top up, raise your cap, or pay per call with x402.",
  "docs": "https://docs.<domain>/errors/insufficient_credits.md",
  "pay_url": "https://snapfzz.com/pay/ps_...",
  "credits_required": 5, "credits_remaining": 2, "request_id": "req_..." } }
```
`pay_url` is a short-lived (24 h) signed checkout link tied to the account: plan upgrade or top-up, amount prefilled, card (Polar) or USDC. The person pays without signing in again; the account balance updates through the AccountDO `grant` call, so the agent's next request succeeds.

Status map: `invalid_input` 400 · `unauthorized` 401 · `insufficient_credits` 402 · `forbidden_tier` / `forbidden_secret` 403 · `not_found` 404 · `rate_limited` 429 (+ `Retry-After`, `retry_after_s`) · `upstream_unavailable` 503 · `internal` 500. Each code has a `.md` page generated from `packages/shared/core/errors.rs` doc comments.

## 10. Observability

- **Analytics Engine** dataset `usage`: index = `account_id`; blobs = `[api_id, key_id, tier, status_code, channel(http|mcp|x402), colo]`; doubles = `[credits, latency_ms, upstream_ms]`. Limit 250 data points per invocation is not a concern (one per request). Retention 3 months; the D1 ledger is the long-term record.
- Logs: one structured JSON line per request (NFR-OBS-1), no payloads (NFR-SEC-5).

## 11. Web app (`packages/web`) in Phase 0

Next.js 16 on Workers via OpenNext. The web app is for people to **watch and pay** (ADR-012 §0), not to do the work. Phase 0 screens only: sign in, API keys (create/roll/revoke), usage (from Analytics Engine SQL API through a server route), balance. Reads `apis.json` and `packages/pricing/*.json` at build time. Visual direction: the UI canvas in `governance/product/design/README.md` (pending owner approval). English only (ADR-013).

## 12. CI (GitHub Actions)

`cargo fmt --check` · `cargo clippy --all-targets -- -D warnings` · `cargo test --workspace` · wasm builds with size report · `bun run catalog:check` · `bun run config:check` · `bun run search:check` · `bun run --filter '*' typecheck lint test` · OpenAPI regenerated and diffed. Deploy on `main` with `wrangler deploy` per Worker (staging env first).

## 13. Work breakdown (one PR each, in order)

| # | PR | Depends on |
|---|---|---|
| 1 | Cargo + bun workspaces, toolchain files, CI skeleton, `packages/shared/core` with `ApiError` + catalog/pricing loaders (`include_str!`) | — |
| 2 | Catalog: add `summary_en`, `name_en`, `tags`, `example_intents` to `apis.json` for all 99 APIs; extend `check-config.ts` | — |
| 3 | `packages/util/workers/util` with `util.echo` stub + golden vector; internal HMAC header | 1 |
| 4 | D1 migrations 0001, key generation/hash in `packages/identity/core`, admin script to create an account + test key | 1 |
| 5 | `packages/billing/workers/account` AccountDO: reserve/commit/release/grant, alarm flush, property tests on spend order | 1, 4 |
| 6 | `packages/gateway/workers/gateway`: routing table, auth + KV, validation, DO metering, headers, errors, Analytics Engine | 3, 4, 5 |
| 7 | Search: index build script, `packages/agents/core::search`, `GET /v1/search`, intents test set | 2 |
| 8 | `packages/agents/workers/mcp`: discover/list/call, three meta-tools + per-API tools via gateway | 6, 7 |
| 9 | OpenAPI emitter, `/openapi.json`, `/llms.txt`, `/llms-full.txt`, error `.md` pages | 1, 2 |
| 10 | `packages/web` shell: auth, keys, usage, balance | 4, 6 |
| 11 | `packages/identity/workers/auth`: OAuth AS (CIMD, DCR, PKCE, refresh rotation), agent grants with daily limits, consent page, `/connect` page | 6, 10 |
| 12 | `packages/cli` (`npx snapfzz`): login, search, describe, call, mcp install | 6, 7, 11 |

PRs 2, 7 and 9 can run in parallel with 3–6.

## 14. Risks and open items

| ID | Item | Plan |
|---|---|---|
| R-1 | One AccountDO caps at ~1,000 req/s; MAX allows 1,000 rps | Leased credit shards for accounts above 500 rps (Phase 1) |
| R-2 | Cloudflare Workflows has no Rust API (TS/Python only); ADR-007 assumes Workflows for jobs | Phase 2: jobs on Queues + DO alarms in Rust, or a thin TS Workflow wrapper. Needs an ADR before Phase 2 |
| R-3 | No Rust MCP SDK on wasm | Hand-rolled stateless JSON-RPC (small surface); revisit if `rmcp` adds wasm |
| R-4 | Vectorize has no `worker` crate binding | Not needed at 99 APIs (index in bundle); use REST or a `wasm-bindgen` extern later |
| R-5 | bge-m3 quality on crypto jargon and Vietnamese queries is unmeasured | Intents test set gates CI; BM25 carries exact ids and jargon |
