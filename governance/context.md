# Snapfzz — Context

One-page summary for every agent. Read it first, and update it when something durable changes. Facts are marked:
- **[Founder]**: stated by the founder;
- **[Research]**: has a source and a date;
- **[Hypothesis]**: not verified.

Last updated: 2026-12-06. Public RPC: Workers read `RPC_<NETWORK>` first, then the public directory filtered by measured capability, with failover (ADR-042, `bun run rpc:test` and `rpc:check`, results in MEM-040); Ethereum has no public endpoint above 100 blocks of `eth_getLogs`, Blast has none, bundlers stay secret-only. GPU decision: no hosted GPU; every GPU tool (CREATE2, CREATE3, vanity address, ZK proving) runs in the CLI, free, and is listed as free on docs and marketing pages (DEC-059, DEC-062, DEC-063, ADR-040, ADR-041; research in MEM-038); these tools are not hosted at all, so no cloud spend (DEC-063); the vanity perk and gacha reward (DEC-060) are open and the catalog, docs and web changes are not done yet. Release 0.1.0: one version for the whole app, the internal Odoo console excluded (DEC-057, DEC-058, ADR-039), `@snapfzz/cli@0.1.0` on npm, tag `v0.1.0` local until pushed (MEM-037). "Deploy" from the founder means merge into main through the gate, then deploy (DEC-056). The home hero shows the agent terminal demo (deployed). Polar on production checked: api.polar.sh, Snapfzz org, no dev payments (MEM-036). Product Hunt launch scheduled for 2026-12-09 (post 1345857), badge in the home hero. `snapfzz_menu` installed on the VPS. Console has no chat and the app menu is in groups (addon `snapfzz_menu`, DEC-055). Business X account is @_solo_engineer, linked in the site footer and `twitter:site` (DEC-054). Console sign-in goes straight into Odoo after Access (addon `snapfzz_access`). Odoo 19 with all six addons runs on the VPS behind Caddy at console.snapfzz.com, behind Cloudflare Access (email one-time PIN, hello@snapfzz.com only) and the secret origin header rule; the origin refuses anything that does not come through Cloudflare (DEC-053). Production and main carry CLI device sign-in (ADR-038), `GET /v1/admin/accounts`, ban ends open sessions, 413 for big bodies. `@snapfzz/cli` built, tested and published as 0.1.0 (ADR-036, ADR-037, ADR-039, MEM-033); web `/app/approvals`; commands lock, scope guard and release script; publishing to npm only when the founder asks. Worker secrets are checked and set from Odoo through the Cloudflare API (addon `snapfzz_secrets`, ADR-035, MEM-032); the founder sets the Cloudflare token in Odoo. Docs and console rebuilt and deployed: an API reference per chain with a Scalar playground, docs search (MiniSearch), English-only catalog, one-click install prompt, and every table on DataTable (sort, filters, pagination, URL state; MEM-031). Our own edge security layer in `packages/security` replaces the Cloudflare WAF and the rate-limiting binding (DEC-052, ADR-033, MEM-029); not deployed yet. 2026-12-05: security pass over billing, payments, identity, gateway, audit log and feedback: fixes merged and deployed (pentest reports summarised in the merge of 2026-12-05); sign-in links bound to the requesting browser (DEC-049); Polar copy and logo set from scripts/polar-copy.ts. Audit log and feedback tickets deployed (ADR-031, ADR-032, DEC-045, DEC-046); LLM crawlers allowed pending a Bot Management token (DEC-047). Rebranded to Snapfzz (DEC-034). MVP started (DEC-020): error codes and docs from code (ADR-020), husky release gate (ADR-021), four-tool MCP (ADR-022), admin on Odoo (ADR-023, ADR-024), API versions as products (ADR-025), one-time feedback URLs (ADR-026), API engine with builders (ADR-027). Credit redenominated to USD 0.01 with millicredits inside (DEC-042, ADR-029). Earlier the same day the repo was reorganized to the gumpbox-hq layout (DEC-018, ADR-018), and packages are split by business domain (DEC-019, ADR-019). ADR-014 and ADR-017 were approved. Logs: every request log is kept 1 year in R2 at `{account_id}/{yyyy}/{mm}/{dd}/{request}.json` (R2 lifecycle rule on `acc_`, 365 days) and 1 year in the D1 index; the perk `logs_export` (replaces `logs_30d`) downloads the year as NDJSON from `GET /v1/logs/export`; built on branch `claude/logs-one-year`, not deployed; deploy runs `scripts/copy-log-keys.ts` for old objects (DEC-066, MEM-041). GPU decision: no hosted GPU; every GPU tool (CREATE2, CREATE3, vanity address, ZK proving) runs in the CLI, free, and is listed as free on docs and marketing pages (DEC-059, DEC-062, DEC-063, ADR-040, ADR-041; research in MEM-038); these tools are not hosted at all, so no cloud spend (DEC-063); the vanity perk and gacha reward (DEC-060) are open and the catalog, docs and web changes are not done yet. Release 0.1.0: one version for the whole app, the internal Odoo console excluded (DEC-057, DEC-058, ADR-039), `@snapfzz/cli@0.1.0` on npm, tag `v0.1.0` local until pushed (MEM-037). "Deploy" from the founder means merge into main through the gate, then deploy (DEC-056). The home hero shows the agent terminal demo (deployed). Polar on production checked: api.polar.sh, Snapfzz org, no dev payments (MEM-036). Product Hunt launch scheduled for 2026-12-09 (post 1345857), badge in the home hero. `snapfzz_menu` installed on the VPS. Console has no chat and the app menu is in groups (addon `snapfzz_menu`, DEC-055). Business X account is @_solo_engineer, linked in the site footer and `twitter:site` (DEC-054). Console sign-in goes straight into Odoo after Access (addon `snapfzz_access`). Odoo 19 with all six addons runs on the VPS behind Caddy at console.snapfzz.com, behind Cloudflare Access (email one-time PIN, hello@snapfzz.com only) and the secret origin header rule; the origin refuses anything that does not come through Cloudflare (DEC-053). Production and main carry CLI device sign-in (ADR-038), `GET /v1/admin/accounts`, ban ends open sessions, 413 for big bodies. `@snapfzz/cli` built, tested and published as 0.1.0 (ADR-036, ADR-037, ADR-039, MEM-033); web `/app/approvals`; commands lock, scope guard and release script; publishing to npm only when the founder asks. Worker secrets are checked and set from Odoo through the Cloudflare API (addon `snapfzz_secrets`, ADR-035, MEM-032); the founder sets the Cloudflare token in Odoo. Docs and console rebuilt and deployed: an API reference per chain with a Scalar playground, docs search (MiniSearch), English-only catalog, one-click install prompt, and every table on DataTable (sort, filters, pagination, URL state; MEM-031). Our own edge security layer in `packages/security` replaces the Cloudflare WAF and the rate-limiting binding (DEC-052, ADR-033, MEM-029); not deployed yet. 2026-12-05: security pass over billing, payments, identity, gateway, audit log and feedback: fixes merged and deployed (pentest reports summarised in the merge of 2026-12-05); sign-in links bound to the requesting browser (DEC-049); Polar copy and logo set from scripts/polar-copy.ts. Audit log and feedback tickets deployed (ADR-031, ADR-032, DEC-045, DEC-046); LLM crawlers allowed pending a Bot Management token (DEC-047). Rebranded to Snapfzz (DEC-034). MVP started (DEC-020): error codes and docs from code (ADR-020), husky release gate (ADR-021), four-tool MCP (ADR-022), admin on Odoo (ADR-023, ADR-024), API versions as products (ADR-025), one-time feedback URLs (ADR-026), API engine with builders (ADR-027). Credit redenominated to USD 0.01 with millicredits inside (DEC-042, ADR-029). Earlier the same day the repo was reorganized to the gumpbox-hq layout (DEC-018, ADR-018), and packages are split by business domain (DEC-019, ADR-019). ADR-014 and ADR-017 were approved. GPU decision: no hosted GPU; every GPU tool (CREATE2, CREATE3, vanity address, ZK proving) runs in the CLI, free, and is listed as free on docs and marketing pages (DEC-059, DEC-062, DEC-063, ADR-040, ADR-041; research in MEM-038); these tools are not hosted at all, so no cloud spend (DEC-063); the four tools have runtime `local` in the catalog (free, `local` tier, `local` block with the CLI command), the gateway answers `local_tool` over HTTP, the docs have `generated/local/` pages, and the vanity perk and reward became `credits_bonus_5` (+5% credits on every monthly grant) and `credits_bonus_25_month` (+25% credits this month, epic) (DEC-067, supersedes DEC-060). The CLI runners are not shipped yet. Release 0.1.0: one version for the whole app, the internal Odoo console excluded (DEC-057, DEC-058, ADR-039), `@snapfzz/cli@0.1.0` on npm, tag `v0.1.0` local until pushed (MEM-037). "Deploy" from the founder means merge into main through the gate, then deploy (DEC-056). The home hero shows the agent terminal demo (deployed). Polar on production checked: api.polar.sh, Snapfzz org, no dev payments (MEM-036). Product Hunt launch scheduled for 2026-12-09 (post 1345857), badge in the home hero. `snapfzz_menu` installed on the VPS. Console has no chat and the app menu is in groups (addon `snapfzz_menu`, DEC-055). Business X account is @_solo_engineer, linked in the site footer and `twitter:site` (DEC-054). Console sign-in goes straight into Odoo after Access (addon `snapfzz_access`). Odoo 19 with all six addons runs on the VPS behind Caddy at console.snapfzz.com, behind Cloudflare Access (email one-time PIN, hello@snapfzz.com only) and the secret origin header rule; the origin refuses anything that does not come through Cloudflare (DEC-053). Production and main carry CLI device sign-in (ADR-038), `GET /v1/admin/accounts`, ban ends open sessions, 413 for big bodies. `@snapfzz/cli` built, tested and published as 0.1.0 (ADR-036, ADR-037, ADR-039, MEM-033); web `/app/approvals`; commands lock, scope guard and release script; publishing to npm only when the founder asks. Worker secrets are checked and set from Odoo through the Cloudflare API (addon `snapfzz_secrets`, ADR-035, MEM-032); the founder sets the Cloudflare token in Odoo. Docs and console rebuilt and deployed: an API reference per chain with a Scalar playground, docs search (MiniSearch), English-only catalog, one-click install prompt, and every table on DataTable (sort, filters, pagination, URL state; MEM-031). Our own edge security layer in `packages/security` replaces the Cloudflare WAF and the rate-limiting binding (DEC-052, ADR-033, MEM-029); not deployed yet. 2026-12-05: security pass over billing, payments, identity, gateway, audit log and feedback: fixes merged and deployed (pentest reports summarised in the merge of 2026-12-05); sign-in links bound to the requesting browser (DEC-049); Polar copy and logo set from scripts/polar-copy.ts. Audit log and feedback tickets deployed (ADR-031, ADR-032, DEC-045, DEC-046); LLM crawlers allowed pending a Bot Management token (DEC-047). Rebranded to Snapfzz (DEC-034). MVP started (DEC-020): error codes and docs from code (ADR-020), husky release gate (ADR-021), four-tool MCP (ADR-022), admin on Odoo (ADR-023, ADR-024), API versions as products (ADR-025), one-time feedback URLs (ADR-026), API engine with builders (ADR-027). Credit redenominated to USD 0.01 with millicredits inside (DEC-042, ADR-029). Earlier the same day the repo was reorganized to the gumpbox-hq layout (DEC-018, ADR-018), and packages are split by business domain (DEC-019, ADR-019). ADR-014 and ADR-017 were approved.

## What it is
- [Founder] A crypto API-as-a-service under Snapfzz (https://snapfzz.com). The catalog has 99 small, pure **functional APIs** (input → output) across EVM, Solana, TON, Sui and Bitcoin ([catalog](../packages/catalog/README.md)).
- [Founder] **Credits and pricing:**
  - credits under exactly three plans, LITE / PRO / MAX, each with chosen benefits and gacha pulls (ADR-004);
  - one credit is USD 0.01 (DEC-042, ADR-029): LITE 3,000, PRO 20,000, MAX 100,000 credits a month; a call costs 0.001 (instant) to 0.5 (container) credits. The code stores integer millicredits (1 credit = 1000 mc), which equal the old ADR-003 credits, so stored data was not migrated (MEM-022);
  - x402 pay-per-call for agents.
- [Founder] **First promotion:** the Year-end sale, 55% off yearly and 35% off monthly (DEC-017). Its assumptions are still open (DEC-014).
- [Founder] **Agent-first:** agents use the service; people watch and pay.
  - "Pay dễ dàng cho human, sử dụng dịch vụ dễ dàng cho agent."
  - MCP, CLI and LLM search come first (ADR-012).
  - Every flow works for an agent without a web page. Every payment is one step for a person: the agent hands them a `pay_url`.
- [Founder] **International market:** the product and the repo are in English (ADR-013).

## State
- Jobs domain (`packages/jobs`, Worker `snapfzz-jobs-jobs`, port 8796): the four queued EVM APIs run on Queues in Rust with results in R2; the perks `priority_queue` and `monthly_free_calls` are on (MEM-042, internal-contracts §8.1). Not deployed: the queues, the R2 bucket and migration 0700 are created at deploy time.
- Building the MVP (DEC-020): EVM first, full business flow. Branch `claude/gifted-goldberg-4y7db7`.
  - Done: the whole Phase 0 business flow, EVM first, in one PR ([#2](https://github.com/Gumpbox/gumpbox-api-platform/pull/2)):
    - shared core, edge helpers and the API engine (ADR-027);
    - identity (magic link, sessions, keys, OAuth for MCP apps);
    - billing (AccountDO, plans, top-ups, dev and Polar checkout, webhooks, draws, benefits, pay links, ledger, Odoo admin API);
    - gateway (keys, versions, reserve/commit/release, feedback URLs, raw events);
    - feedback, usage (indexer and read), MCP (four tools);
    - EVM: 9 APIs, v1;
    - web wired to the real backend.
  - Proof: `bun run dev:stack` + `bun run test:e2e` passes 17 of 17 steps (sign-in → keys → checkout → calls → failed calls free → versions → feedback → draw → top-up → insufficient credits → usage → MCP).
  - Not yet proven: Polar against the real Polar API (needs `POLAR_*` product and discount ids), the Odoo addon on a running Odoo, `GET /v1/admin/accounts`, deploy to Cloudflare.
  - Merged into main on 2026-12-05. Rebranded to Snapfzz the same day (DEC-034): public site on `snapfzz.com`, signed-in product and sign-in on `platform.snapfzz.com` (DEC-037), API on `api.snapfzz.com`, plus `auth.`, `billing.`, `usage.`, `mcp.`; Workers `snapfzz-*`, keys `snapfzz_live_`/`snapfzz_test_`. Deploy with `bun scripts/deploy.ts` (settings in `deploy/production.json`). Sign-in email through Resend from `no-reply@updates.snapfzz.com` (DEC-033, DEC-034); it needs `updates.snapfzz.com` verified in Resend and a key allowed to send from it. The repo moves to the Snapfzz GitHub org (founder transfers it). Verified on production on 2026-12-05 (MEM-018); Polar products, discounts and webhook are set up in the Snapfzz org by `scripts/polar-setup.ts` (MEM-019); the platform runs one cron trigger on billing that runs tasks by `task_id` (DEC-035). `AccountDO` runs in its own Worker `snapfzz-billing-account` since 2026-12-05 (ADR-028, MEM-020). The old `gbx-*` resources and `gumpbox-console` were deleted.
  - Status page (DEC-044, ADR-030): `snapfzz-status-probe` checks 7 public URLs once a minute from a Durable Object alarm into its own D1 `snapfzz-status`; `snapfzz.com/status` and a landing strip show the measured data. Deployed 2026-12-05 at `status.snapfzz.com`.
  - Edge security (DEC-052, ADR-033), built 2026-12-06 and not deployed:
    - The guard is ported from th.legal and the ban list from seitrace-workspace. There is no Cloudflare WAF.
    - The guard runs first on the gateway, MCP, identity, billing (except the Polar webhook), usage read, status probe and web.
    - Worker `snapfzz-security-security` stores bans, events and settings in D1 (migration 0600) and publishes the ban snapshot to KV `security:snapshot`.
    - Odoo manages it through `/v1/admin/security/*` (Security menu, 5-minute sync).
    - Deploy: migrate, then deploy the security Worker first, then the other Workers and the web app. New secret `SECURITY_INGEST_SECRET`.
  - Next: add chains (Solana, TON, Sui, Bitcoin) as new engines; the business layer should not change.
- PR #1 (design and layout) merged into main on 2026-12-05.

## Admin (ADR-023, DEC-024, DEC-025)
- [Founder] The internal admin is Odoo Community with the `snapfzz_admin` addon in `packages/admin`: ERP and a Salesforce-style CRM for leads and marketing. No HR modules; the team is agentic workflows, which operate Odoo through its API.
- Odoo runs on the VPS behind a Cloudflare Tunnel and Access, not on Cloudflare compute (DEC-031, MEM-016).
- Five addons in `packages/admin` (admin, theme, sales UX, revenue, workflows). They were installed and tested on a real Odoo 19 test database (28 tests pass) but have never run against the real platform: the admin API and webhook sender on the Workers do not exist yet. Sales are managed in Odoo; price definitions stay in `packages/pricing` and are synced to Odoo products (ADR-024).
- Audit log (ADR-031, DEC-045): the gateway puts the redacted request and response into the raw event; the indexer writes `{account_id}/{yyyy}/{mm}/{dd}/{request}.json` to R2 and a slim index to `usage_call`, both kept 1 year (DEC-066, was `audit/{slug}/` kept forever and 30 days, DEC-046); web `/app/logs` and `/app/logs/[id]` read `GET /v1/logs`. Deployed 2026-12-05.
- Feedback tickets (ADR-032, DEC-045): the web has `/app/feedback`, a messenger-style page for reports and answers. The team answers from Odoo (`snapfzz.feedback.ticket`, 5-minute sync, Reply and Close). Deployed 2026-12-05; Odoo still needs the addon upgrade and the parameter `snapfzz.feedback_api_base`. Open web item: version picker per API (ADR-025).

## Architecture (ADR-014 to ADR-017)
- **Workers:** one Worker per module. Chain Workers are stateless.
- **Billing:**
  - The gateway admits requests from credit leases.
  - The only per-request write is one raw event to Basin Pipelines (Iceberg on R2).
  - `indexer` aggregates the events every minute and settles idempotently.
- **Data:**
  - D1 is the record for user and transactional data, including the sharded credit ledger.
  - The AccountDO is a cache that can be rebuilt.
  - Write-once chain data is stored on R2 as Parquet.
- **Runtimes:**
  - revm in Workers;
  - LiteSVM, solc, the TON emulator and toolchains in Containers;
  - Sui simulation over provider gRPC;
  - rust-bitcoin.
- **Nodes:** no self-hosted nodes at launch. Provider RPC covers every API that reads chain state.
- Full write-up: [`product/design/architecture.md`](product/design/architecture.md).

## Founder preferences
- [Founder] **Site language:** every word on the site and in the catalog is English; `*_vi` fields are kept but never shown (2026-12-06).
- [Founder] **Language:** writes in Vietnamese, addressed as "anh"; the agent is "em".
- [Founder] **Answers:** short and concrete, with one recommendation, not a survey of options. Ask only when blocked.
- [Founder] **Wording:** follow the `gumpbox-wording` skill in gumpbox-hq (DEC-037 there). The founder calls hype and filler "slop": no taglines, no marketing adjectives, short sentence-case labels. Only the landing pages (home, pricing, blog) and customer emails may use a marketing tone; docs, the app, API schemas and error text use plain SaaS words (2026-12-06, e.g. "Error. No credits used.", not "Never charged.").
- [Founder] **Visual taste:**
  - Rejected the Snapfzz console design system (yellow, Binance-style) as "xấu, taste khác", and a dark terminal-style site as "kỳ cục".
  - Wants a normal SaaS site, with both light and dark mode.
  - Reference: Tripo Studio for pricing and draws.
  - The logo is the orange lightning mark from `0xtrou/snapfzz` (DEC-034), in `packages/design-system/brand`.
  - Canvas: [`product/design/README.md`](product/design/README.md).
- [Founder] **Product taste:**
  - Functional APIs that scale with compute and logic. No detection, labelling or data moats (ADR-001).
  - Wedges that an "LLM wrapper" can't easily copy.
  - Attractive packaging: plans with chosen benefits and gacha.
  - No extra rules, legal or game-theory text in the product UI ("rườm rà vừa limit").
- [Founder] **Stack:** Rust backend, Next.js frontend, TypeScript (bun) for the rest. Cloudflare Workers is home (ADR-002, ADR-005).
- [Founder] **Payments:** no US company, so no direct Stripe. Use a merchant of record, Polar first (ADR-011, DEC-001).
- [Founder] **Billing:**
  - Never a bottleneck: write every request raw, then aggregate (ADR-015).
  - A failed call never costs credits, whatever the cause (FR-CR-2).
- [Founder] **Data placement:** user and transactional data on D1; chain data on R2 to save money (ADR-016).
  - A VPS (4 cores, 8 GB) is available for later. Database files never go on an `rclone mount`.
- [Founder] **Code layout:** packages are split by domain or business, so that debugging stays in one folder (ADR-019).
- [Founder] **Errors and docs:** every error has a stable code with a knowledge-base page; reference docs are generated from code and never drift (ADR-020).
- [Founder] **Release gate:** no dependence on CI. A husky `pre-merge-commit` hook gates merges into main. Files stay under 1,000 lines. No TODO-style comments: "Fuck bullshit comments" (ADR-021).
- [Founder] **MCP:** four discovery tools, after Seitrace MCP (ADR-022). Option to mount the server as a folder with OpenAI's mcpfs: read-only resources (catalog, one page per API, pricing, errors) and the `snapfzz` skill through the MCP Skills extension, labelled "Developer preview" on the site (ADR-034, MEM-030).
- [Founder] **Versions:** each major (1.0.0, 2.0.0, 3.0.0) is a product with its own price, docs and dates; at most three live; minor and patch stay backward compatible (ADR-025).
- [Founder] **Feedback:** every response carries a one-time feedback URL agents can post to at once (ADR-026).
- [Founder] **Engine:** build APIs with a factory/builder abstraction, like an engine (ADR-027).
- [Founder] **CLI:** one npm package `@snapfzz/cli`; sign-in in the OS credential store; sensitive changes approved on the website; never touch other agents' runtimes or configs ("đừng động vào runtime của các agent khác"); commands from a factory builder with a release cycle and a conventional-commit guard; terminal logo small enough that no edge looks broken (ADR-036, ADR-037).
- [Founder] **Workflow:** hands the repo to other agents. Keep records current so work continues without the original conversation.

## Chain heads
- ADR: [ADR-041](adrs/ADR-041-every-gpu-tool-in-the-cli-listed-as-free.md), index in [`adrs/README.md`](adrs/README.md).
- DEC: [DEC-065](decisions/DEC-065-container-apis-on-the-vps.md). Open: DEC-001, DEC-004 to DEC-014, DEC-060 (DEC-003 is superseded by DEC-059, DEC-061 by DEC-062).
- MEM: [MEM-028](memory/MEM-028-workers-rate-limiting-binding.md), [MEM-029](memory/MEM-029-own-limiter-replaces-rate-limiting-binding.md), [MEM-030](memory/MEM-030-mcpfs-client-behaviour.md), [MEM-031](memory/MEM-031-url-state-without-usesearchparams.md), [MEM-032](memory/MEM-032-cloudflare-worker-secrets-api.md), [MEM-033](memory/MEM-033-credential-stores-in-ci.md), [MEM-034](memory/MEM-034-forwarded-error-codes-need-the-registry.md), [MEM-035](memory/MEM-035-odoo-static-cache-and-detached-upgrades.md), [MEM-036](memory/MEM-036-vps-mcp-over-json-rpc-and-polar-prod-check.md), [MEM-037](memory/MEM-037-npm-staged-publish-and-tag-pushes.md), [MEM-038](memory/MEM-038-gpu-provider-research-salt-mining.md), [MEM-039](memory/MEM-039-evm-containers-on-the-vps-and-compiler-pins.md), [MEM-042](memory/MEM-042-jobs-on-queues-credits-held-until-the-end.md).

## Open decisions (founder)
| DEC | Question |
|---|---|
| [DEC-001](decisions/DEC-001-polar-account-and-entity.md) | Polar approval and the entity name |
| [DEC-004](decisions/DEC-004-rpc-providers.md) | RPC providers, two per chain |
| [DEC-005](decisions/DEC-005-dashboard-auth.md) | Dashboard sign-in methods |
| [DEC-006](decisions/DEC-006-zklogin-prover-fit.md) | Does the zkLogin prover fit a container? |
| [DEC-007](decisions/DEC-007-final-prices-after-beta.md) | Final prices after beta |
| [DEC-008](decisions/DEC-008-repository-license.md) | Repository license |
| [DEC-009](decisions/DEC-009-ui-direction.md) | UI direction |
| [DEC-010](decisions/DEC-010-agent-trial.md) | Agent self-serve trial |
| [DEC-011](decisions/DEC-011-mcp-oauth-server-language.md) | MCP OAuth server in Rust or TypeScript |
| [DEC-012](decisions/DEC-012-jobs-without-rust-workflows.md) | Jobs without a Rust Workflows API |
| [DEC-013](decisions/DEC-013-agent-daily-spend-default.md) | Default daily spend per agent |
| [DEC-014](decisions/DEC-014-year-end-sale-details.md) | Year-end sale assumptions |
| [DEC-060](decisions/DEC-060-vanity-perk-and-reward-after-local-only.md) | What replaces the vanity perk and gacha reward |
