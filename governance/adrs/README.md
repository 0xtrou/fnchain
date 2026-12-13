# Architecture Decision Records

Short records of decisions that shape the platform. Read them before changing anything they cover. To add one, follow [`.claude/skills/write-adr/SKILL.md`](../../.claude/skills/write-adr/SKILL.md). Founder decisions and open questions are DEC records in [`../decisions/`](../decisions).

| # | Decision | Status |
|---|---|---|
| [ADR-001](ADR-001-functional-apis-only.md) | Sell pure functional APIs only; no detection, labels or data moats | Accepted |
| [ADR-002](ADR-002-cloudflare-primary-platform.md) | Cloudflare is the primary platform; GPU work runs outside | Accepted |
| [ADR-003](ADR-003-credit-unit-and-compute-tiers.md) | One credit unit, priced by compute tier | Superseded by ADR-029 |
| [ADR-004](ADR-004-three-plans-benefits-gacha.md) | Exactly three plans (LITE/PRO/MAX) with chosen benefits and gacha | Accepted |
| [ADR-005](ADR-005-stack-rust-backend-nextjs-frontend.md) | Rust backend, Next.js frontend, TypeScript for everything else | Accepted |
| [ADR-006](ADR-006-non-custodial-no-private-keys.md) | Never touch private keys or custody funds | Accepted |
| [ADR-007](ADR-007-async-jobs-and-gpu.md) | Async jobs on Queues/Workflows/Containers; quoted GPU jobs | Accepted |
| [ADR-008](ADR-008-agent-channel-mcp-x402.md) | Agents reach us through MCP and x402 | Superseded by ADR-012 |
| [ADR-009](ADR-009-monorepo-layout-chain-modules.md) | Monorepo with one crate and one Worker per chain | Accepted |
| [ADR-010](ADR-010-catalog-and-config-as-source-of-truth.md) | `apis.json` and the pricing config (now `packages/pricing`) are the source of truth | Accepted |
| [ADR-011](ADR-011-payments-polar-and-stablecoins.md) | Payments through Polar (merchant of record) plus direct stablecoins | Proposed |
| [ADR-012](ADR-012-agent-first-mcp-and-llm-search.md) | Agent-first: MCP and LLM search ship with the MVP | Accepted |
| [ADR-013](ADR-013-international-market-english-first.md) | International market, English-first product with its own look | Accepted |
| [ADR-014](ADR-014-workers-per-module-and-split-data-stores.md) | One Worker per module; split write stores (accounts, indexing) and read path | Accepted |
| [ADR-015](ADR-015-usage-billing-from-raw-events.md) | Usage billing from raw events: raw log per request, leases for admission, indexer aggregates and settles | Accepted |
| [ADR-016](ADR-016-data-placement-d1-records-r2-chain-data.md) | Data placement: D1 is the record for user and transactional data (sharded ledger); R2 Parquet for chain data; VPS DBs on local disk | Accepted |
| [ADR-017](ADR-017-chain-runtimes-and-self-hosted-nodes.md) | Chain runtimes (revm, LiteSVM, official TON emulator, Sui gRPC, rust-bitcoin); no self-hosted nodes and no indexer client at launch | Accepted |
| [ADR-018](ADR-018-repo-layout-mirrors-gumpbox-hq.md) | Repository layout mirrors gumpbox-hq: `governance/` chains (ADR, DEC, MEM), `packages/` bun workspace | Accepted |
| [ADR-019](ADR-019-packages-by-domain.md) | Packages are split by business domain: each holds its logic, Workers, containers, migrations and tests | Accepted |

Template:

```md
# ADR-NNN · Title

- Status: Proposed | Accepted | Superseded by ADR-NNN
- Date: YYYY-MM-DD

## Context
## Decision
## Consequences
```
| [ADR-020](ADR-020-error-codes-and-docs-from-code.md) | Error codes (`type` + `code`) from registries in code; OpenAPI, API pages, error knowledge base, `llms.txt` and pricing tables generated from code and checked | Accepted |
| [ADR-021](ADR-021-local-release-gate.md) | Husky release gate on merge into main (not CI); files under 1,000 lines; no unfinished-code markers | Accepted |
| [ADR-022](ADR-022-mcp-four-discovery-tools.md) | MCP server: four tools (`list_resources`, `list_resource_actions`, `get_resource_action_schema`, `invoke_resource_action`), data generated from code | Accepted |
| [ADR-023](ADR-023-admin-on-odoo.md) | Admin on Odoo Community (ERP and CRM) with a Gumpbox addon; Python allowed in `packages/admin` only | Accepted |
| [ADR-024](ADR-024-sales-in-odoo-prices-stay-in-config.md) | Sales run in Odoo; price definitions stay in `packages/pricing` | Accepted |
| [ADR-025](ADR-025-api-versions-as-products.md) | Each major version of an API is a product (own price, docs, dates); at most three live; minor/patch stay backward compatible, checked by a schema lock | Accepted |
| [ADR-026](ADR-026-one-time-feedback-urls.md) | One-time, signed feedback URL on every API response; new `feedback` domain | Accepted |
| [ADR-027](ADR-027-api-engine-factory-builder.md) | API engine: every API version built with `ApiBuilder`, one `Engine` per domain used by Workers, golden-vector tests and docs | Accepted |
| [ADR-028](ADR-028-account-do-in-its-own-worker.md) | `AccountDO` runs in its own Worker (`snapfzz-billing-account`), moved with `transferred_classes` | Accepted |
| [ADR-029](ADR-029-credit-redenominated-to-one-cent.md) | One credit is USD 0.01; per-call prices are fractions (`0.001`); the code stores and computes integer millicredits; customers see credit strings | Accepted |
| [ADR-030](ADR-030-uptime-probe-and-status-page.md) | Uptime probe on a Durable Object alarm (no cron), checks of public URLs into its own D1 `snapfzz-status`, public `GET /v1/status` and `/status` page | Superseded by ADR-052 |
| [ADR-032](ADR-032-feedback-tickets-as-conversations.md) | A feedback report is a ticket with a conversation: account replies from the dashboard, team replies from Odoo through admin-token endpoints, unread flag, three statuses | Accepted |
| [ADR-031](ADR-031-audit-log-of-requests.md) | Audit log: the request and response ride in the one raw event (redacted, capped at 32 KB a body), one R2 object per request per account, D1 `usage_call` as a slim 30-day index, `GET /v1/logs` and `/v1/logs/{id}` | Accepted |
| [ADR-034](ADR-034-mcpfs-option-resources-and-skill.md) | mcpfs option: the MCP server adds read-only resources (catalog, API pages, pricing, errors) and the `snapfzz` skill through the Skills extension; four tools unchanged | Accepted |
| [ADR-033](ADR-033-own-edge-security-layer.md) | Our own edge security layer, no Cloudflare WAF: guard first on every public Worker and the web (severe signatures, bursts, bans), owner-managed bans and watch events in a new `security` domain, ban snapshot in KV, Odoo admin | Accepted |
| [ADR-035](ADR-035-worker-secrets-from-odoo.md) | Worker secrets from Odoo: addon `snapfzz_secrets` checks and sets Worker secrets through the Cloudflare API, one value on every Worker that lists a name, `KEY_PEPPER` locked, values never kept | Accepted |
| [ADR-036](ADR-036-snapfzz-cli-console-scope-approvals.md) | Snapfzz CLI: one npm package `@snapfzz/cli`, built-in OAuth client with a `console` scope, sensitive changes need an approval on the website, tokens in the OS credential store, never touches other agents, commands from a factory builder with a versions lock | Accepted |
| [ADR-037](ADR-037-cli-release-cycle.md) | CLI release cycle: `commands.lock.json` versions every command, commits touching the CLI are scoped `cli`, version and changelog from those commits, publish only on request; streamed output (`logs tail`, `logs list --all`, `call --batch`, `call --raw`), output scrubbing, disk cache, CI on three systems | Accepted |
| [ADR-038](ADR-038-cli-device-sign-in.md) | CLI sign-in with a one-time code (OAuth device grant, RFC 8628) for `snapfzz-cli` only: `/oauth/device_authorization`, polling `/oauth/token`, `/device` on the website signed in; `--loopback` keeps the redirect | Accepted |
| [ADR-039](ADR-039-one-app-version-and-release.md) | One app version in `Cargo.toml` carried by every package, the CLI and its lock; `scripts/version.ts --check` in the gate; root `scripts/release.ts` tags `v<version>`, writes `CHANGELOG.md`, publishes the CLI; replaces the CLI-only version of ADR-037 | Accepted |
| [ADR-040](ADR-040-salt-and-vanity-tools-run-locally.md) | Salt and vanity tools (`evm.create2.salt`, `evm.create3.salt`, `multi.vanity.address`) run in the CLI on the customer's machine, free and listed; no hosted GPU, no quotes for them; runner rules; narrows ADR-007 | Accepted |
| [ADR-041](ADR-041-every-gpu-tool-in-the-cli-listed-as-free.md) | All four `external-gpu` tools (CREATE2, CREATE3, vanity address, ZK proving) run in the CLI, free, with no hosted GPU, and are listed as free on docs and marketing pages; widens ADR-040 | Accepted |
| [ADR-042](ADR-042-rpc-resolver-secret-first-public-failover.md) | RPC resolver in the edge crate: `RPC_<NETWORK>` secret first, then the public directory filtered by measured capability, failover in listed order, 30 s per-isolate health memory; bundlers secret-only; `rpc:check` per-API gate | Accepted |
| [ADR-043](ADR-043-visual-and-document-apis.md) | Visual and document APIs: SVG built in `shared/render` and rasterized with resvg and embedded Geist, one inline image object, `util` and `solana` domains, PDFs per ADR-044, `white_label` flag from billing through the gateway, `output_digest` vectors | Accepted |
| [ADR-044](ADR-044-pdfs-built-in-rust.md) | PDFs are built in Rust from SVG pages with `svg2pdf` (vendored: ordered maps and a pointer-width-free hash make the bytes repeat); no Browser Run; catalog runtime `worker`; supersedes the Browser Run line of ADR-002 | Accepted |
| [ADR-045](ADR-045-engine-host-on-the-vps-for-heavy-compute.md) | Engine host container on the VPS (`packages/host/containers/engine-host`): native `POST /internal/call` with the Worker contract and ADR-042 resolver, `POST /internal/jobs/run` streaming a job's result back; catalog `"host": "vps"` per version; chain and jobs Workers forward, `upstream_unavailable` when it is down; `ENGINE_HOST_ORIGIN` unset runs in the Worker | Accepted |
| [ADR-046](ADR-046-free-jackpot-in-billing.md) | Free jackpot (DEC-070) in the billing Worker: `GET /v1/jackpot`, `POST /v1/jackpot/spin`; the auth channel picks the pot (website human, CLI agent); AccountDO orders one account's spins; one D1 batch moves the pot (IP cap, `MIN(remaining, prize)`, idempotent on the spin id); bonus grant keyed on the spin, expires after 4 hours | Accepted |
| [ADR-047](ADR-047-engine-host-signature-v2-and-limits.md) | Engine host requests signed with v2 (`hostsig`): headers the host reads, method, path, body digest, timestamp and a single-use nonce; unsigned `X-Snapfzz-*` headers refused; `INTERNAL_ACCEPT_V1` only for a rolling deploy; body sizes, socket timeouts, a 25 s call pool and a 15 min job limit in the host, repeated in Caddy | Accepted |
| [ADR-048](ADR-048-one-full-text-search-for-agents.md) | One full-text search (BM25F over generated `search.json`, stems, prefixes, one typo, paged with a total, suggestions on no match) for MCP `list_resources`, keyless `GET /v1/search` (burst rule `burst-search`) and `snapfzz search`; embeddings deferred; `llms.txt` and `llms-full.txt` generated from code with every Markdown page served | Accepted |
| [ADR-049](ADR-049-plan-changes-upgrade-now-downgrade-next-cycle.md) | Plan changes on the one Polar subscription: upgrades now with `proration_behavior: invoice` and extra credits by the same fraction, checked against our own quote (±1 cent per line); downgrades at the next cycle with `next_period` and a cancellable `scheduled_change`; refunds and disputes of those orders; `subscription: null` when no plan is in force | Accepted |
| [ADR-050](ADR-050-first-party-analytics-proxy-and-consent.md) | First-party analytics (DEC-073): web middleware forwards `/ingest/*` to PostHog (US) with no cookies, auth or visitor IP; `skipTrailingSlashRedirect` with the slash redirect in middleware; consent cookie `snapfzz_consent` on both hosts, memory-only before a choice; one `before_send` gate (`lib/analytics/sanitize.ts`). | Accepted |
| [ADR-051](ADR-051-contracts-abis-and-idls-in-packages-contracts.md) | Contracts, ABIs and IDLs in `packages/contracts`: `<chain>/<id>/abi.json` (or `idl.json`) copied from an authoritative source and `meta.json` (addresses by chain id, `source_url`, `licence`); `evm/signatures.json`; test contracts in `evm/fixtures`; generated `index.json` (`contracts:check` in the gate); Rust reads it through `snapfzz-contracts`, generated and checked at build time | Accepted |
| [ADR-052](ADR-052-uptime-by-uptimerobot.md) | Uptime by UptimeRobot (DEC-074): 8 HTTP monitors every 5 minutes on `/health` routes and `robots.txt`, never SSR pages; public page `stats.uptimerobot.com/xfs3ddVM46` linked from the footer, console, docs, `llms.txt` and `snapfzz status`; `/status` a permanent redirect; `packages/status`, its Worker, D1 `snapfzz-status` and `SNAPFZZ_STATUS_ORIGIN` removed; supersedes ADR-030 | Superseded by ADR-054 |
| [ADR-054](ADR-054-self-hosted-deploy-config-and-billing-off.md) | Self-hosted Fnchain (DEC-079): one gitignored deploy config (`--config`, `FNCHAIN_DEPLOY_CONFIG`, default `deploy/local.json`; template `deploy/example.json`); `billing.enabled` false by default sets `BILLING_ENABLED` and `NEXT_PUBLIC_FNCHAIN_BILLING`: unmetered reservations, `billing.disabled` on commercial routes, web hides pricing, checkout and the jackpot; hosts, status page and analytics are configuration; supersedes ADR-052 | Accepted |
