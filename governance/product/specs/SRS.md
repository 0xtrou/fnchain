# Software Requirements Specification — Snapfzz

| | |
|---|---|
| Version | 0.1 (draft for implementation) |
| Status | Approved direction, not yet implemented |
| Source of truth for APIs | [`packages/catalog/apis.json`](../../../packages/catalog/apis.json) |
| Source of truth for pricing | [`packages/pricing/`](../../../packages/pricing) |
| Decisions | [`governance/adrs/`](../../adrs) |

Requirement IDs (`FR-*`, `NFR-*`) are stable: reference them in commits, PRs and tests. Keywords **MUST**, **SHOULD**, **MAY** follow RFC 2119.

---

## 1. Introduction

### 1.1 Purpose
This document specifies what the Snapfzz must do so that coding agents and engineers can build it without the original design conversation. It covers the HTTP API, metering and credits, the three subscription plans with benefits and gacha, async jobs, the agent channel (MCP and x402), the dashboard, and the non-functional constraints of running on Cloudflare.

### 1.2 Product summary
A crypto **API-as-a-service** made of many small, **pure functional APIs**: each takes an input and returns an output (for example *raw Solana transaction → decoded JSON*, *pool state + order → quote*, *trade data → PnL card PNG*). The product does **not** sell proprietary datasets, wallet labels or detection scores ([ADR-001](../../adrs/ADR-001-functional-apis-only.md)). Value comes from correctness across chains, compute, and convenience.

Chains: **EVM**, **Solana**, **TON**, **Sui**, **Bitcoin**, plus chain-agnostic utilities. The current catalog has **99 APIs** in 10 business groups.

### 1.3 Scope
In scope: public HTTP API `/v1`, credit metering, plans LITE / PRO / MAX, benefits, gacha, async jobs, webhooks, MCP server, x402 pay-per-call, customer dashboard and marketing/docs site, admin tooling.

Out of scope: custody of funds or keys, detection/AML/risk scoring, on-chain indexing of full chain history, trading on behalf of users.

### 1.4 Definitions
| Term | Meaning |
|---|---|
| Functional API | Stateless input → output endpoint. May read chain state through RPC but stores nothing about the input beyond logs. |
| Credit | Unit of usage, USD 0.01 at list price. Every call debits credits by compute tier ([ADR-029](../../adrs/ADR-029-credit-redenominated-to-one-cent.md), which supersedes ADR-003). Shown with up to three decimals (`0.001`); counted internally in integer millicredits. |
| Compute tier | `instant` (1 cr), `light` (5), `document` (20), `heavy` (50), `container` (500), `gpu` (quoted). |
| Job | Async execution of a heavy, container or GPU API. Has an id, status and result stored in R2. |
| Quote | Price offer for a GPU job (depends on difficulty) that the customer must accept before the job runs. |
| Benefit | Monthly perk chosen by a subscriber from `packages/pricing/benefits.json`. |
| Gacha pull | Random bonus reward granted with a plan, from `packages/pricing/gacha.json`. |
| Pity | Counter that forces a legendary reward after N pulls without one. |
| x402 | HTTP 402-based pay-per-call protocol (USDC) used by AI agents without an account. |
| MCP | Model Context Protocol; our remote MCP server exposes APIs as tools for agents. |

### 1.5 References
- [`packages/catalog/README.md`](../../../packages/catalog/README.md) — every API with endpoint, chain, tier, runtime.
- [`packages/catalog/explorer.html`](../../../packages/catalog/explorer.html) — interactive catalog and pricing/gacha simulator.
- [`AGENTS.md`](../../../AGENTS.md) — how to work in this repository.

---

## 2. Overall description

### 2.1 Product perspective
```mermaid
flowchart LR
  C[Client app / SDK] -->|API key| GW
  A[AI agent] -->|MCP or x402| GW
  subgraph CF[Cloudflare]
    GW[Gateway Worker - Rust] -->|service binding| CH[Chain Workers - Rust/WASM<br/>evm, solana, ton, sui, bitcoin, util]
    GW --> DO[(Account Durable Object<br/>credits, rate limit)]
    GW --> D1[(D1: accounts, plans,<br/>keys, jobs, ledger)]
    GW --> Q[[Queues / Workflows]]
    Q --> JW[Job Workers - Rust]
    JW --> CT[Containers - Rust services<br/>+ third-party toolchains]
    JW --> BR[Browser Run]
    JW --> R2[(R2: inputs, results)]
    WEB[Next.js app<br/>dashboard, docs, pricing] --> GW
  end
  JW -->|signed job| GPU[External GPU pool]
  CH --> RPC[(RPC providers)]
  JW --> WH[Customer webhooks]
```

### 2.2 User classes
| User | Typical APIs | Plan |
|---|---|---|
| Wallet / payment app team | tx build, decode, signature verify, payment links | PRO |
| Trading bot / Telegram bot | quotes, routing, PnL cards, charts | PRO–MAX |
| Telegram mini app (TON) | payouts, `ton_proof`, fees | LITE–PRO |
| Sui app | zkLogin prover and address, PTB | PRO |
| Token / NFT launch team | Merkle airdrop, cNFT, NFT render, vanity contracts | PRO (bursty) |
| Accountant / fund ops | CSV → ledger, tax report, statements | PRO |
| AI agent | decode, build tx, quote, verify, via MCP / x402 | none (x402) or any plan |
| Operator (us) | admin console, pricing config, abuse handling | — |

### 2.3 Operating environment
- Backend: **Rust only** for our code ([ADR-005](../../adrs/ADR-005-stack-rust-backend-nextjs-frontend.md)). Gateway and chain Workers use `workers-rs` compiled to WASM. Container services are Rust binaries; they MAY invoke third-party toolchains (solc, Anchor, Sui Move, Tact/Tolk, ffmpeg, a Groth16 prover) as subprocesses.
- Frontend: **Next.js** (App Router, TypeScript) deployed to Cloudflare Workers with OpenNext.
- Everything else that is not Rust (SDK, scripts, tooling, tests of the TS SDK) is **TypeScript**. No plain JavaScript files.
- Cloudflare limits that shape the design (Workers Paid, checked Dec 2026): 128 MB memory per isolate, CPU up to 5 min per request (default 30 s), 1 s startup, 64 MiB Worker size, 10,000 subrequests; Containers up to 4 vCPU / 12 GiB / 20 GB disk per instance; no GPUs.

### 2.4 Constraints
- C-1: Never accept, generate, store or log private keys, seeds or mnemonics ([ADR-006](../../adrs/ADR-006-non-custodial-no-private-keys.md)).
- C-2: Every API MUST be listed in `packages/catalog/apis.json` before it is implemented.
- C-3: Prices, credits, benefits and gacha odds MUST come from `packages/pricing/*.json`, never hard-coded.
- C-4: Exactly three plans: LITE, PRO, MAX ([ADR-004](../../adrs/ADR-004-three-plans-benefits-gacha.md)).

### 2.5 Assumptions and dependencies
- Paid RPC providers exist for each chain (at least two per chain for failover).
- Payments go through MoonPay Commerce, in crypto and by card through its on-ramp ([ADR-053](../../adrs/ADR-053-payments-through-moonpay-commerce.md)); it is not a merchant of record, so Snapfzz handles tax, refunds and invoices. Direct stablecoin payments (USDT/USDC) are supported as well.
- The salt and vanity tools run locally in the CLI and are free, so no GPU provider is integrated for them ([ADR-040](../../adrs/ADR-040-salt-and-vanity-tools-run-locally.md), DEC-059). ZK proving also runs locally and free ([ADR-041](../../adrs/ADR-041-every-gpu-tool-in-the-cli-listed-as-free.md), DEC-062).

---

## 3. Functional requirements

### 3.1 Gateway and API conventions
- **FR-GW-1** All public endpoints live under `https://api.<domain>/v1/`. Breaking changes require `/v2`.
- **FR-GW-2** Authentication by API key in `Authorization: Bearer <key>`. Keys are random 32-byte secrets with a public prefix (`snapfzz_live_`, `snapfzz_test_`); only a hash is stored.
- **FR-GW-3** Requests without a key MAY be served through x402 (FR-AG-3).
- **FR-GW-4** Every response carries `X-Request-Id`; metered responses also carry `X-Credits-Used` and `X-Credits-Remaining`, in credits with up to three decimals (`0.001`).
- **FR-GW-5** Errors use one JSON shape ([ADR-020](../../adrs/ADR-020-error-codes-and-docs-from-code.md)):
  ```json
  { "error": { "type": "invalid_input", "code": "evm.invalid_hex", "message": "human readable", "field": "tx",
    "fix": "what to do next", "docs": "https://snapfzz.com/docs/errors/evm.invalid_hex", "retryable": false, "request_id": "req_..." } }
  ```
  `type` is the broad class and sets the HTTP status. `code` is the exact, stable reason, declared in code with `errors!`; each code has a generated knowledge-base page. The list of types and codes is generated: [`packages/docs/generated/errors/`](../../../packages/docs/generated/errors/README.md).
- **FR-GW-6** Every endpoint validates input against its JSON Schema (generated from the Rust types, see FR-DOC-1) and rejects with `invalid_input` before any work.
- **FR-GW-7** Rate limits per plan (`rate_limit_rps` in `plans.json`), enforced per account, returning `429` with `Retry-After`.
- **FR-GW-8** Requests are routed to per-chain Workers through service bindings, so no single Worker exceeds the size and startup limits.
- **FR-GW-9** Request body limit 1 MB for sync APIs, answered with `413 body_too_large` (type `invalid_input`). Larger inputs go through upload (FR-JOB-2).
- **FR-GW-10** Input fields that are URLs MUST pass an SSRF guard (public hosts only, no private IP ranges, size and time limits).

### 3.2 Catalog APIs
- **FR-API-1** Each API in `apis.json` is implemented at its `endpoint` with request/response types defined in Rust (`serde` + `schemars`).
- **FR-API-2** APIs with runtime `worker` are synchronous and return within the tier budget (NFR-PERF-1).
- **FR-API-3** APIs marked `(job)` in their endpoint are asynchronous (section 3.5).
- **FR-API-4** Every API ships with **golden test vectors** (known input → known output) taken from specs, reference implementations or on-chain data, stored under `packages/<chain>/vectors/` (ADR-019).
- **FR-API-5** APIs that read chain state go through the RPC layer (FR-RPC-*). They take no customer-supplied RPC endpoint (DEC-076).
- **FR-API-6** Responses SHOULD include a short `summary` string where it helps an agent (decoders, tx builders), alongside structured data.
- **FR-API-7** Deterministic APIs MUST return byte-identical output for identical input (enables caching, see NFR-PERF-3).

### 3.3 MVP API set (Phase 1)
Built first because they are high volume, low compute and run on Workers ("gold mine" in the catalog):

| ID | Why first |
|---|---|
| `multi.tx.build` (EVM + Solana first) | Highest-volume intent API |
| `evm.tx.decode`, `evm.calldata.encode` | Decoder pair every app needs |
| `solana.tx.decode`, `solana.account.decode` | Biggest Solana pain point; hard to copy |
| `solana.tx.optimize`, `solana.fee.priority` | "Transaction too large" / dropped tx |
| `multi.address.convert`, `solana.address.derive`, `ton.jetton.wallet-address` | Cheap, universal |
| `evm.sig.verify`, `solana.sig.verify`, `ton.proof.verify` | Login flows |
| `evm.amm.quote` (Uniswap v2/v3), `solana.amm.quote` (Raydium CPMM, Orca Whirlpool, pump.fun curve) | Bots and agents |
| `multi.card.pnl`, `multi.chart.render` | Growth channel; Rust `resvg` |

### 3.4 Credits and metering
- **FR-CR-1** Each API has a `credit_tier`; credits per call come from `packages/pricing/credit-tiers.json`. One credit is USD 0.01; per-call prices are fractions of a credit (`instant` 0.001). All stored and computed amounts are integer millicredits (1 credit = 1000 mc); customers see credits as decimal strings ([ADR-029](../../adrs/ADR-029-credit-redenominated-to-one-cent.md)).
- **FR-CR-2** Credits are debited **only on success** (2xx). A call that fails costs nothing, whatever the cause: invalid input, upstream or RPC error, timeout, internal error, rate limit or rejection (owner, 2026-12-05). Failed jobs are refunded in full.
- **FR-CR-3** Every request is written as a raw event (id = request id) to an append-only log before billing; the raw log is the source of truth for usage. Admission uses credit leases from an **Account Durable Object** (one per account), which never leases more than the balance, and enforces rate limits. ([ADR-015](../../adrs/ADR-015-usage-billing-from-raw-events.md))
- **FR-CR-4** An indexer aggregates raw events in 1-minute windows (deduplicated by event id, successful calls only), settles each account idempotently, and writes permanent billing tables; a daily reconciliation recomputes each day from the raw log. Raw events carry: account, key or agent grant, api id, tier, credits, pricing version, latency, status. Analytics Engine is for live dashboards only.
- **FR-CR-5** Monthly grant on renewal: `credits_month` from the plan plus gacha credit rewards for that month.
- **FR-CR-6** No overage ([DEC-050](../../decisions/DEC-050-no-overage-prepaid-only.md)). A call spends the plan's monthly credits (and bonus lots), then prepaid top-ups. When both are empty the call fails with `insufficient_credits`, costs nothing, and nothing is billed afterwards. There is no spending cap setting.
- **FR-CR-7** Alerts by email and webhook at 80% and 100% of monthly credits.
- **FR-CR-8** Prepaid credit top-ups MAY be bought in USDT/USDC on top of a plan.
- **FR-CR-9** Benefit effects modify metering: e.g. `pnl_unlimited` makes `multi.card.pnl` and `multi.chart.render` free; `wallet_x2` halves credits for the wallet API set; `rate_x2` doubles the rate limit.

### 3.5 Async jobs, uploads, webhooks, quotes
- **FR-JOB-1** `POST <endpoint>` for a job API returns `202` with `{ "job_id", "status": "queued", "poll": "/v1/jobs/{id}" }`.
- **FR-JOB-2** Large inputs use `POST /v1/uploads` → presigned R2 URL; the job references the upload id.
- **FR-JOB-3** `GET /v1/jobs/{id}` returns `queued | running | succeeded | failed | cancelled`, progress if known, and on success a time-limited signed result URL.
- **FR-JOB-4** Jobs run on Queues + Workflows (chunked work), Containers, Browser Run or the external GPU pool, per the API's `runtime`.
- **FR-JOB-5** Webhooks: customers register URLs; events `job.succeeded`, `job.failed`, `credits.threshold`. Payloads are signed with HMAC-SHA256 (`X-Snapfzz-Signature`, timestamp included), retried with exponential backoff for 24 h.
- **FR-JOB-6** Hosted GPU APIs require a quote (none today: the salt and vanity tools are local, ADR-040): `POST /v1/quotes` with the job input → price in credits and ETA; `POST /v1/quotes/{id}/accept` starts the job. Quotes expire after 15 minutes.
- **FR-JOB-7** PRO and MAX can run `heavy`, `container` and `gpu` tiers; LITE gets `forbidden_tier`. MAX jobs go to a priority queue.
- **FR-JOB-8** Results are kept in R2 for 7 days, then deleted.

### 3.6 RPC layer
- **FR-RPC-1** A Rust RPC client per chain with at least two upstream providers, health checks, failover and per-provider timeouts.
- **FR-RPC-2** Read-only calls MAY be cached at the edge when the result is immutable (finalized blocks, deployed bytecode, IDLs).
- **FR-RPC-3** The platform never broadcasts transactions on behalf of users in v1.

### 3.7 Plans, benefits and gacha
Configuration: [`plans.json`](../../../packages/pricing/plans.json), [`benefits.json`](../../../packages/pricing/benefits.json), [`gacha.json`](../../../packages/pricing/gacha.json).

| | LITE | PRO | MAX |
|---|---|---|---|
| Price / month | $29 | $149 | $599 |
| Credits / month | 3,000 | 20,000 | 100,000 |
| Benefit slots | 1 | 3 | 5 |
| Gacha pulls / month | 1 | 3 | 10 |
| Monthly guarantee | — | ≥ 1 Rare | ≥ 1 Epic |
| Rate limit | 50 rps | 250 rps | 1,000 rps |
| Tiers | instant, light, document | all | all + priority queue |
| SLA | — | 99.9% | 99.95% |

Annual billing: −20%, +1 benefit slot, ×2 gacha pulls.

- **FR-PL-1** Exactly the three plans above; values are read from config.
- **FR-PL-2** Upgrades take effect immediately (prorated); downgrades at period end.
- **FR-BN-1** Each billing period the subscriber picks up to `benefit_slots` benefits (+ extra slots won from gacha). Benefits above the plan's level (`min_plan`) cannot be picked.
- **FR-BN-2** The selection can be changed once per period; until changed, the previous period's selection carries over.
- **FR-GA-1** Pulls are granted at each renewal (`gacha_pulls_month`, ×2 annual). Unused pulls carry over one period.
- **FR-GA-2** Pull results are computed **server-side** with a CSPRNG using the rarity weights in config; the client only animates the result.
- **FR-GA-3** Pity: pulls since the last legendary are counted per account across periods; reaching `legendary_hard_pity` forces a legendary.
- **FR-GA-4** Monthly guarantee: if the last pull of a period would leave the period without a reward at or above the plan's `gacha_monthly_guarantee`, that pull is upgraded to the guaranteed rarity.
- **FR-GA-5** Rewards are applied automatically by effect type (`credits_pct`, `credits_flat`, `benefit_trial`, `benefit_slot`, `free_calls`, `free_jobs`, `discount_next_invoice`, `bundle`, `plan_upgrade`). `plan_upgrade` on MAX falls back to its `fallback_on_top_plan` effect.
- **FR-GA-6** Every pull is stored (account, period, rarity, reward, pity before/after) for support and analytics.
- **FR-GA-7** Odds and reward lists shown in the UI are rendered from the same config the server uses.

### 3.8 Agent channel
- **FR-AG-0** Agents are the primary user: every live API is discoverable and callable through four MCP tools: `list_resources` (with optional `query` search, shared with `GET /v1/search`), `list_resource_actions`, `get_resource_action_schema` and `invoke_resource_action` ([ADR-022](../../adrs/ADR-022-mcp-four-discovery-tools.md)). The CLI and HTTP offer the same steps.
- **FR-AG-1** A remote **MCP server** (Rust, on Workers) exposes exactly those four tools. Resource = `<chain>.<area>`, action = the last part of the API id. Its data (`packages/docs/generated/mcp.json`) is generated from the Rust specs and schemas (ADR-020).
- **FR-AG-2** MCP authenticates with an API key or OAuth; calls are metered like HTTP calls.
- **FR-AG-3** **x402** pay-per-call for keyless requests on `instant` and `light` tiers: the gateway answers `402` with a USDC payment requirement, verifies payment, serves the call, and settles the payment only if the call succeeds (2xx); a failed call is not charged. x402 price is roughly 10× plan price per credit; the response includes a hint to subscribe.

### 3.9 Frontend (Next.js)
- **FR-UI-1** Marketing site with catalog browser (from `apis.json`), pricing page with the three plans, benefit picker preview and gacha odds.
- **FR-UI-2** Docs site: generated API reference (OpenAPI), guides per chain, SDK docs.
- **FR-UI-3** Dashboard: sign up / sign in, API keys (create, roll, revoke), usage charts by API and day, credit balance and cap, plan and billing, benefit selection, gacha machine with pull history and pity counter, webhooks (create, test, delivery log), job list, quotes.
- **FR-UI-4** The gacha UI animates results returned by the server and shows odds from config (FR-GA-7). It shows no extra rules text beyond odds, guarantees and pity.
- **FR-UI-5** English UI by default for all visitors; Vietnamese is an optional locale later ([ADR-013](../../adrs/ADR-013-international-market-english-first.md)). Copy follows the `gumpbox-wording` skill (gumpbox-hq, DEC-037).
- **FR-UI-6** Admin console (role-gated): accounts, manual credit grants, refunds, abuse suspensions, config preview.

### 3.10 Billing and payments
- **FR-BL-1** Subscriptions, yearly plans and top-ups through **MoonPay Commerce**, in crypto and by card through its on-ramp, behind a Rust `PaymentProvider` trait ([ADR-053](../../adrs/ADR-053-payments-through-moonpay-commerce.md)). Signed MoonPay webhooks drive payment and subscription state; each payment grants credits once. Snapfzz issues its own invoices.
- **FR-BL-2** Stablecoin payments (USDT on TRON/EVM/Solana/TON, USDC) for plans and top-ups, with +5% bonus credits.
- **FR-BL-3** Failed payment: 7-day grace period, then downgrade to read-only dashboard; API calls return `insufficient_credits`.

### 3.11 SDK and documentation
- **FR-DOC-1** JSON Schemas are generated from Rust types (`schemars`). The OpenAPI 3.1 document, API pages, error knowledge base, `llms.txt` and pricing tables are generated from code by `snapfzz-docs` into `packages/docs/generated/`, and the release gate blocks a merge into main when they differ from the code ([ADR-020](../../adrs/ADR-020-error-codes-and-docs-from-code.md), [ADR-021](../../adrs/ADR-021-local-release-gate.md)).
- **FR-DOC-2** A TypeScript SDK (`packages/sdk-ts`) is generated from the OpenAPI document and published to npm.
- **FR-DOC-3** `packages/catalog/README.md` is regenerated from `apis.json` (`bun run catalog:build`); CI fails if stale.

---

## 4. Non-functional requirements

### 4.1 Performance
- **NFR-PERF-1** Server-side p95 latency (excluding upstream RPC time): `instant` ≤ 20 ms, `light` ≤ 150 ms, `document` ≤ 5 s, sync total including RPC ≤ 1.5 s p95.
- **NFR-PERF-2** Each chain Worker cold-starts within Cloudflare's 1 s startup limit; WASM size is tracked in CI with a budget per Worker.
- **NFR-PERF-3** Deterministic responses MAY be cached by input hash; cached hits still debit credits.

### 4.2 Availability and reliability
- **NFR-REL-1** Monthly availability targets: PRO 99.9%, MAX 99.95%, `sla_9999` benefit 99.99% (measured at the gateway).
- **NFR-REL-2** RPC failover within one request when a provider errors or times out.
- **NFR-REL-3** Jobs are idempotent by `Idempotency-Key` header; retries never double-charge.

### 4.3 Correctness
- **NFR-COR-1** Each API has golden vectors (FR-API-4) and property tests where math is involved (AMM, Merkle, fees).
- **NFR-COR-2** Quote engines MUST match on-chain results to the smallest unit (wei, lamport, nanoton, MIST) on recorded fixtures.
- **NFR-COR-3** Decoders are cross-checked against at least one reference implementation in tests.

### 4.4 Security
- **NFR-SEC-1** C-1 is enforced: request validation rejects fields that look like private keys or mnemonics (`forbidden_secret`), and logs redact them.
- **NFR-SEC-2** API keys hashed (SHA-256 with pepper); dashboard sessions use secure, HTTP-only cookies.
- **NFR-SEC-3** Containers run without credentials to customer data, with network egress restricted to what the job needs.
- **NFR-SEC-4** Webhook signing secrets are per endpoint and rotatable.
- **NFR-SEC-5** Request payloads are not logged by default; metadata only. Redacted request and response bodies of every call are kept for 1 year (DEC-066, ADR-031); `logs_export` lets the account download them as NDJSON.
- **NFR-SEC-6** Every public Worker and the web app run our own security guard before any other work ([ADR-033](../../adrs/ADR-033-own-edge-security-layer.md), DEC-052; no Cloudflare WAF). The guard:
  - refuses banned IPs, fingerprints, accounts, emails and email domains with `security.banned` (403);
  - answers known scanner probes with a 404 (`security.refused` when hard ban is on);
  - limits per-address bursts on sign-in, OAuth, feedback and unknown keys with `security.too_many_requests` (429);
  - never blocks a valid request because of an internal error: it fails open.
- **NFR-SEC-7** Security events are stored without secrets: query values such as `code`, `state` and `token` are redacted, and so are credential headers. Events are kept 90 days. Bans, events and settings are managed from the Odoo admin, and a ban reaches every location within about two minutes.

### 4.5 Observability
- **NFR-OBS-1** Structured logs with `request_id`, account, API id, tier, latency, status.
- **NFR-OBS-2** Metrics per API: calls, errors, p50/p95, credits; per upstream provider: errors, latency.
- **NFR-OBS-3** Cost dashboard: Cloudflare CPU-ms, Container seconds, Browser Run time and GPU spend per API vs revenue.

### 4.6 Maintainability
- **NFR-MNT-1** Rust: `cargo fmt`, `cargo clippy -D warnings`, `cargo test` in CI. TypeScript: `tsc --noEmit`, ESLint, Prettier.
- **NFR-MNT-2** One domain package per chain (`packages/<chain>`, ADR-019); shared types in `packages/shared/core`. No chain package depends on another chain package.

---

## 5. External interfaces

### 5.1 HTTP API example
```http
POST /v1/solana/tx/decode
Authorization: Bearer snapfzz_live_xxx
Content-Type: application/json

{ "tx": "AQAB...base64", "encoding": "base64" }
```
```http
HTTP/1.1 200 OK
X-Request-Id: req_01J...
X-Credits-Used: 0.001
X-Credits-Remaining: 19876.543

{
  "summary": "Swap 1.5 SOL for 212.4 USDC on Jupiter",
  "instructions": [ { "program": "JUP6...", "name": "route", "args": { } } ],
  "accounts": [ ],
  "fee_lamports": 5000
}
```

### 5.2 Webhook payload
```json
{
  "id": "evt_...",
  "type": "job.succeeded",
  "created_at": "2026-12-03T10:00:00Z",
  "data": { "job_id": "job_...", "api": "evm.merkle.distribution", "result_url": "https://..." }
}
```
Header `X-Snapfzz-Signature: t=<unix>,v1=<hex hmac of "t.body">`.

---

## 6. Data model (D1 unless noted)

| Entity | Key fields |
|---|---|
| `account` | id, email, name, country, created_at, status |
| `api_key` | id, account_id, prefix, hash, mode (live/test), created_at, last_used_at, revoked_at |
| `subscription` | account_id, plan_id, billing (month/year), period_start, period_end, status, cap_usd |
| `credit_ledger` | D1 `ledger` shards (ADR-016): id, account_id, delta, reason (grant, usage, gacha, refund, topup, adjustment; `overage` is no longer written, DEC-050), ref (unique), created_at. Usage: one row per account per hour |
| `raw_event` | Basin Pipelines → Iceberg on R2 (ADR-015): event_id, account, key or agent grant, api_id, tier, credits, pricing_version, latency_ms, status. Analytics Engine gets a sampled copy for live dashboards |
| `benefit_selection` | account_id, period, benefit_ids[], changed_at |
| `gacha_pull` | id, account_id, period, rarity, reward_id, pity_before, pity_after, created_at |
| `gacha_state` | account_id, pity, pulls_available, pulls_carried |
| `job` | id, account_id, api_id, status, input_ref, result_ref, credits, error, created_at, finished_at |
| `quote` | id, account_id, api_id, input_hash, credits, eta_s, expires_at, accepted_at |
| `webhook_endpoint` | id, account_id, url, secret_hash, events[], enabled |
| `webhook_delivery` | id, endpoint_id, event_id, attempt, status_code, next_retry_at |
| Account DO state | Rebuildable cache: live balance, leases, minute settlements, rate-limit window, cap state |
| Chain data | R2 Parquet (ADR-016), partitioned by chain, dataset and date |

---

## 7. Release plan

| Phase | Content | Exit criteria |
|---|---|---|
| 0. Foundation | Monorepo, CI, gateway Worker skeleton, auth, Account DO, ledger, error format, OpenAPI generation, Next.js app shell | Test key can call a stub API, credits debited, dashboard shows usage |
| 1. MVP APIs + agent path | Section 3.3 set, plans + billing, benefits, gacha, TS SDK, docs; MCP server, LLM search, CLI, `llms.txt` ([ADR-012](../../adrs/ADR-012-agent-first-mcp-and-llm-search.md)) | 16 APIs live with golden vectors; first paying customers |
| 2. Jobs | Queues/Workflows, uploads, webhooks, Browser Run (PDF), Containers; ledger/tax, Merkle, compile, NFT preview | Job APIs with refund on failure, webhook retries |
| 3. Agents | x402 pay per call, MCP OAuth polish | An agent without an account can pay per call |
| 4. GPU and ZK | Local runners in the CLI for the salt, vanity and ZK proving tools, free and listed as free (ADR-040, ADR-041), zkLogin prover | The GPU tools run from the CLI; docs and marketing list them as free |
| 5. Breadth | Remaining catalog APIs by volume rank | Catalog coverage ≥ 80% |

---

## 8. Acceptance criteria (platform level)
1. A new account on LITE can create a key, call an `instant` API, see `X-Credits-Used: 0.001`, and see the call in the dashboard within 1 minute.
2. Calling a `heavy` API on LITE returns `403 forbidden_tier`.
3. A failed job leaves the balance unchanged (refund recorded in the ledger).
4. With rarity weights from config, 1,000,000 simulated pulls land within ±0.2 percentage points of each weight; pity and monthly guarantee hold in property tests.
5. Changing a price in `plans.json` changes the pricing page and billing without code changes.
6. `bun run catalog:check`, `bun run config:check`, `cargo clippy -D warnings`, `cargo test` and `tsc --noEmit` pass in CI.

---

## 9. Open questions
Tracked in [`governance/decisions/`](../../decisions).
