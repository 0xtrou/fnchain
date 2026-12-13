# Design

| Doc | What it covers | Status |
|---|---|---|
| [`phase-0-technical-design.md`](phase-0-technical-design.md) | How to build Phase 0 (foundation) and the agent path of Phase 1: workspace, gateway, Account DO, D1, metering, errors, search, MCP, CI, task breakdown | Draft for implementation |
| Solana rollout: [`solana-rollout-plan.md`](solana-rollout-plan.md) | How the 24 planned Solana APIs are built: what exists, the `io` line of each API, the decisions the plan rests on, one foundation wave, 7 lanes with file ownership, the Definition of Done, the judge passes, the prompt of every agent and the risks | Approved (2026-12-08), in execution on `feat/solana-apis` |
| [`agent-connect-oauth.md`](agent-connect-oauth.md) | Connecting agents: supported MCP clients, one-click links, OAuth server requirements, API-key fallback, CLI | Draft for implementation |
| UI design canvas: <https://claude.ai/artifact/7VPXk6KgGKYitfSfUVwfKo> (private to the owner) | Visual direction for the website and dashboard ([ADR-013](../../adrs/ADR-013-international-market-english-first.md)) | Full SaaS site, awaiting owner review. Marketing: Home, Pricing, Docs (Connect an agent), Blog, Legal (Terms), Sign in. App: Overview, Settings / API keys, Billing, Draws, Pay link. Shared components: Nav, Footer, App sidebar |
| Canvas snapshot in the repo: [`packages/design-system/canvas/`](../../../packages/design-system/canvas/README.md) | Page files and `site.css` from the canvas, for `packages/web` | Snapshot 2026-12-05 |
| Console API: [`console-api.md`](console-api.md) | Contract between `packages/web` and the auth, billing and read Workers | Draft for implementation |
| Performance and indexes: [`performance-and-indexes.md`](performance-and-indexes.md) | D1 query inventory with plans, index changes, retention and cleanup, hot-path costs, performance and architecture findings | Living; `bun run sql:check` keeps the plans true |
| Internal contracts: [`internal-contracts.md`](internal-contracts.md) | How the Workers call each other: ports, bindings, AccountDO protocol, raw events, feedback | Draft for implementation |
| Architecture overview: <https://claude.ai/artifact/BBa38yjwdWRJDhQP284DTW> (private to the owner) | One page on the request path, Workers, billing, data placement, runtimes and capacity ([ADR-014](../../adrs/ADR-014-workers-per-module-and-split-data-stores.md) to [ADR-017](../../adrs/ADR-017-chain-runtimes-and-self-hosted-nodes.md)) | Published 2026-12-05 |

Decisions behind these: [ADR-012](../../adrs/ADR-012-agent-first-mcp-and-llm-search.md) (agent-first, MCP + LLM search in Phase 1) and [ADR-013](../../adrs/ADR-013-international-market-english-first.md) (international, English-first).

## Brand
- Logo (DEC-079, 2026-12-13): [`packages/design-system/brand/`](../../../packages/design-system/brand) holds the Fnchain mark (SVG master `fnchain.svg`, PNG 16–1024) and the "fnchain" lockups for light and dark. The mark is two interlocked links on a slate tile: slate `#0F1B1E`, mist `#E8F3F0`, teal `#2BC4A8`, deep teal `#1F9A84`. The wordmark is Geist Bold with "fn" in teal. `bun packages/web/scripts/build-brand.ts` renders the PNGs; `sync:brand` copies them to the web. The earlier Snapfzz mark belongs to the Snapfzz business and is not in the repo.
- Themes: every site and app screen has light and dark mode, driven by CSS variables on `.site[data-theme]`. The pricing hero and the Draws page stay dark in both.
- Mobile: one set of styles with a 640 px breakpoint (`site.css` `m-*` classes). The canvas has a 390 px board for every page. On phones the nav collapses to logo, "View on GitHub" and a menu button; the app sidebar becomes a top bar.
- Architecture: [`architecture.md`](architecture.md) — one Worker per module, write store A (AccountDO + D1 `core`), write store B (Basin Pipelines, Analytics Engine, Queue `ledger`), CQRS read shards. ADR-014, Proposed.
