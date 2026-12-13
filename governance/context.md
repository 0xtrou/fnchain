# Fnchain — Context

One-page summary for every agent. Read it first, and update it when something durable changes. Facts are marked:
- **[Founder]**: stated by the founder;
- **[Research]**: has a source and a date;
- **[Hypothesis]**: not verified.

Last updated: 2026-12-13 (the codebase became Fnchain, an open-source, source-only MIT project, DEC-079; self-hosted deploy config and billing off by default, ADR-054; Workers Free limits, MEM-065). The context before the change, under the old name, is in [`archive/context-2026-12-08-before-fnchain.md`](archive/context-2026-12-08-before-fnchain.md).

## What it is
- [Founder] **Fnchain** is an open-source, self-hostable toolkit of small, pure **functional blockchain APIs** (input → output) across EVM, Solana, TON, Sui and Bitcoin. The catalog has 99 APIs ([catalog](../packages/catalog/README.md)); EVM, Solana and multi-chain APIs are live in the code.
- [Founder] **Source-only, MIT** (DEC-079, 2026-12-13): no hosted service, no sales, no support promise. People run it on their own Cloudflare account and, for heavy engines, their own VPS ([`docs/self-host.md`](../docs/self-host.md)). The founder may resume commercial work later if payment policy changes.
- [Founder] **Why:** the payment providers did not approve the blockchain API product (MEM-062, MEM-064).
- [Founder] **The name Snapfzz belongs to a different business**, a world model provider built on https://github.com/0xtrou/hrlwm. Nothing in this repo may present itself as Snapfzz. Old ADR, DEC and MEM records are history and keep the word.
- [Founder] **Production is shut down separately** by the founder's team. No agent touches Cloudflare, npm, Polar or the VPS from this repo.
- **Repository:** `https://github.com/Snapfzz/fnchain` until the founder moves it (one constant: `GITHUB_URL` in `packages/web/lib/site.ts`; also `GITHUB` in `packages/docs/generator/src/llms.rs` and the CLI `package.json`).

## State
- Rename (2026-12-13, PR `claude/fnchain-open-source`): crates `fnchain-*`, npm `@fnchain/*` and `@fnchain/cli`, the `fnchain` CLI binary, Workers `fnchain-<domain>-<worker>`, `X-Fnchain-*` and `Fnchain-Version` headers, `FNCHAIN_*` env vars, D1 `fnchain-core`, KV `fnchain-keys`, R2 `fnchain-raw` and `fnchain-jobs`, key prefixes `fnchain_live_` and `fnchain_test_`, Odoo addons `fnchain_*`. Real domains are gone: hosts come only from an operator's deploy config (`YOUR_DOMAIN` tokens in `deploy/example.json`, refused by `scripts/deploy.ts` until filled in); docs use relative paths; tests use `localhost`.
- Brand: an original Fnchain mark (two interlocked links on a slate tile `#0F1B1E`, light link `#E8F3F0`, teal link `#2BC4A8`) and the wordmark "fnchain" with "fn" in teal. Sources in `packages/design-system/brand/*.svg`; PNGs from `bun packages/web/scripts/build-brand.ts`. The Snapfzz logo files are removed. The image renderer (`packages/shared/render/src/brand.rs`), the CLI pixel art, the admin theme, the web palette, OG images and blog covers use the new mark.
- Deploy config (ADR-054): `deploy/example.json` is the template; an operator's `deploy/local.json` is gitignored; `scripts/deploy.ts --config <path>` or `FNCHAIN_DEPLOY_CONFIG` picks another file.
- Billing off by default (ADR-054): `billing.enabled` false → `BILLING_ENABLED=0` on every Worker (unmetered reservations; `billing.disabled` on commercial routes) and `NEXT_PUBLIC_FNCHAIN_BILLING=0` on the web (no pricing, checkout, billing pages or jackpot). Usage events are still written.
- Analytics and status page: off unless a deployment sets `NEXT_PUBLIC_POSTHOG_KEY` or `NEXT_PUBLIC_FNCHAIN_STATUS_URL`.
- Known leftovers: the `evm.sig.verify` golden vectors keep the message "Sign in to Snapfzz", because they carry real signatures and recorded calls made on a local anvil chain; re-signing needs that fixture chain.
- Before the change: the platform (gateway, identity, billing, usage, jobs, agents/MCP, security, feedback, engine host, web, CLI, Odoo admin) was built and deployed to the old production; the Solana rollout plan (`product/design/solana-rollout-plan.md`) was in progress. Details in the archived context.

## Architecture (ADR-014 to ADR-017, ADR-054)
- **Workers:** one Worker per module, Rust (`workers-rs`). Chain Workers are stateless.
- **Metering:** the only per-request write is one raw event; `indexer` aggregates every minute and settles idempotently. With billing on, the gateway admits requests from credit leases held by the AccountDO and a failed call costs nothing; with billing off, reservations hold 0 credits.
- **Data:** D1 (`fnchain-core`) is the record for user and transactional data; the AccountDO (SQLite) is a cache that can be rebuilt; write-once data goes to R2.
- **Heavy engines:** APIs whose catalog version says `"host": "vps"` are forwarded to the engine host (`packages/host`) when `ENGINE_HOST_ORIGIN` is set (ADR-045). Workers Free gives 10 ms of CPU per request (MEM-065).
- Full write-up: [`product/design/architecture.md`](product/design/architecture.md).

## Founder preferences
- [Founder] **Language:** writes in Vietnamese, addressed as "anh"; the agent is "em". The repo and the site are in English.
- [Founder] **Answers:** short and concrete, with one recommendation, not a survey of options. Ask only when blocked.
- [Founder] **Wording:** follow the `gumpbox-wording` skill in gumpbox-hq (DEC-037 there): plain words, no hype, short sentence-case labels. The site describes Fnchain as an open-source, self-hostable functional blockchain API toolkit, with "View on GitHub" and "Self-host", and no sales language.
- [Founder] **Visual taste:** a normal SaaS site with light and dark mode. The Fnchain mark must be original and must not adapt the Snapfzz lightning mark or its amber.
- [Founder] **Product taste:** functional APIs that scale with compute and logic. No detection, labelling or data moats (ADR-001).
- [Founder] **Stack:** Rust backend, Next.js frontend, TypeScript (bun) for the rest. Cloudflare Workers is home (ADR-002, ADR-005).
- [Founder] **Code layout:** packages split by domain (ADR-019). Errors have stable codes and docs come from code (ADR-020). Files under 1,000 lines, no TODO-style comments (ADR-021).
- [Founder] **Workflow (DEC-069, DEC-071):** every change is a pull request that passes `bun run gate` in the agent's own container; the founder approves and merges; commits carry the founder's identity (`trou`) and the agent's `Co-Authored-By:` trailer. Hand-offs between agents rely on these records.

## Chain heads
- ADR: [ADR-054](adrs/ADR-054-self-hosted-deploy-config-and-billing-off.md), index in [`adrs/README.md`](adrs/README.md). ADR-053 is reserved by the open PR #40 (moot after DEC-079).
- DEC: [DEC-079](decisions/DEC-079-fnchain-open-source-source-only-mit.md). DEC-078 is reserved by the open PR #40 (moot).
- MEM: [MEM-065](memory/MEM-065-workers-free-plan-limits-for-self-hosting.md), [MEM-064](memory/MEM-064-fastspring-refused-no-mor-accepts-snapfzz.md), [MEM-063](memory/MEM-063-hand-run-gate-checked-no-commit.md).

## Open decisions (founder)
| DEC | Question |
|---|---|
| [DEC-004](decisions/DEC-004-rpc-providers.md) | RPC providers, two per chain |
| [DEC-005](decisions/DEC-005-dashboard-auth.md) | Dashboard sign-in methods |
| [DEC-006](decisions/DEC-006-zklogin-prover-fit.md) | Does the zkLogin prover fit a container? |
| [DEC-009](decisions/DEC-009-ui-direction.md) | UI direction |
| [DEC-011](decisions/DEC-011-mcp-oauth-server-language.md) | MCP OAuth server in Rust or TypeScript |
| [DEC-012](decisions/DEC-012-jobs-without-rust-workflows.md) | Jobs without a Rust Workflows API |
| [DEC-060](decisions/DEC-060-vanity-perk-and-reward-after-local-only.md) | What replaces the vanity perk and gacha reward |

Commercial questions (DEC-010 agent trial, DEC-013 agent daily spend default, DEC-014 year-end sale) wait until billing is revived. DEC-001, DEC-002, DEC-007, DEC-008 and DEC-077 are superseded by DEC-079.
