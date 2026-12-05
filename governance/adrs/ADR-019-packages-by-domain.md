# ADR-019 · Packages are split by business domain

- Status: Accepted
- Date: 2026-12-05
- Supersedes: the `packages/web`, `workers/*`, `crates/*` and `containers/*` split in [ADR-018](ADR-018-repo-layout-mirrors-gumpbox-hq.md). The rest of ADR-018 stands.

## Context
The owner decided on 2026-12-05 ([DEC-019](../decisions/DEC-019-packages-by-domain.md)) that packages are split by domain and business, so that debugging is not a hunt across folders.

ADR-018 had split code by technology: `workers/`, `crates/` and `containers/`. With that split, a billing bug would be spread over:
- a Worker in `workers/`;
- a crate in `crates/`;
- migrations in `db/`;
- tests elsewhere.

No application code exists yet, so changing the layout costs nothing now.

## Decision
1. **One package per domain.** A domain package holds everything for that domain, so one folder answers "where is the bug":
   ```
   packages/<domain>/
     README.md            what the domain owns: APIs, stores, Workers, alerts, how to debug it
     core/                pure Rust crate: no I/O, native-testable, wasm-compatible
     workers/<name>/      workers-rs adapters (wrangler.toml), thin
     containers/<name>/   Rust services that wrap toolchains, when needed
     migrations/          D1 migrations for the tables this domain owns
     vectors/             golden vectors (FR-API-4) and fixtures
     package.json         only if the domain has TypeScript
   ```
2. **Domains:**

   | Package | Owns | Workers | Stores it writes |
   |---|---|---|---|
   | `gateway` | Key auth, admission by lease, routing, x402 | `gateway` | `raw_events` (append) |
   | `identity` | Accounts, API keys, OAuth server, agent grants, sessions | `auth` | D1 `core`: account, api_key, agent_grant |
   | `billing` | Balances, leases, credit ledger, plans and subscriptions, checkout, `pay_url`, invoices, promotions, draws | `account` (AccountDO), `billing` | AccountDO, D1 `ledger`, D1 `core`: subscription, order, invoice |
   | `usage` | Raw events → usage: aggregation, settlement, reconciliation, read models, dashboard reads | `indexer`, `read` | Iceberg billing tables, D1 `read-*` |
   | `jobs` | Async jobs, quotes, job webhooks | `jobs` | `JobDO`, R2 |
   | `agents` | MCP server, LLM search, CLI | `mcp` | search index (build time) |
   | `evm`, `solana`, `ton`, `sui`, `bitcoin` | That chain's APIs and toolchain containers | `chain-<chain>` | none (stateless) |
   | `util` | Chain-agnostic APIs: cards, charts, PDFs, timelock, VRF | `util` | none |
   | `catalog` | The API list (`apis.json`) | — | — |
   | `pricing` | Plans, tiers, benefits, gacha, promotions | — | — |
   | `web` | Site, docs, dashboard (Next.js) | `web` | — |
   | `sdk-ts` | TypeScript SDK and OpenAPI generation | — | — |
   | `design-system` | Brand marks | — | — |
   | `shared` | `core` (ApiError, ids, money, OpenAPI emitter) and `rpc` (multi-provider client). No business logic. | — | — |

3. **Boundaries:**
   - A domain writes only its own stores. Another domain reaches it through a service binding, never through its tables.
   - Chain domains never depend on each other (ADR-009).
   - Every domain may depend on `shared`, `catalog` and `pricing`. Nothing depends on `web`.
4. **Naming, so logs lead to the folder:**
   - Workers are deployed as `gbx-<domain>-<worker>` (`gbx-billing-account`).
   - Rust crates are named `gbx-<domain>-core` and `gbx-<domain>-<worker>`.
   - Every log line, error and raw event carries `domain`.
5. **Workspaces:**
   - Cargo members: `packages/*/core`, `packages/*/workers/*`, `packages/*/containers/*`, `packages/shared/*`.
   - Bun workspaces stay `packages/*`: only domains with a `package.json` join.

## Consequences
- A bug report that names an API id or a Worker maps to one folder: the chain or domain package.
- Tables are grouped by owning domain. D1 `core` has two owners, `identity` and `billing`, each with its own migration folder. Each README lists the tables it owns.
- Some shared logic must be placed on purpose: metering lives in `usage/core`, and search in `agents/core`. `shared` stays small.
- The Phase 0 design, skills and docs use these paths.
