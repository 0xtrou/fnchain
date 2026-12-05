# Project history

How the direction was reached (design conversation, 2026-12-03). Decisions are in `docs/decisions/`.

1. **Started from email infrastructure.** The owner looked at an email-sending API (Unosend, Resend-like) and asked where to get clean servers and IPs. Advice given: start on Amazon SES, own MTA (KumoMTA) and IP space only at high volume. Not pursued further; this repo is not an email product.
2. **Pivot to crypto API-as-a-service.** Options explored: on-chain webhooks, crypto payments, notification APIs, multi-chain asset/NFT/FT data APIs, and "wisdom" (insight) APIs for AI agents.
3. **Detection / data-moat ideas rejected.** Address poisoning, drainer detection, wallet labelling, token risk scores were proposed and **rejected** by the owner. They want functional input → output APIs that scale with compute and logic, like "pdf → image" ([ADR-0001](../docs/decisions/0001-functional-apis-only.md)).
4. **Functional catalog built.** EVM first, then Solana, TON and Sui (Bitcoin pieces too). Result: 99 APIs in 10 business groups, rated by estimated volume, compute and runtime → `docs/catalog/`.
5. **Cloudflare fit checked** against current Workers/Containers/Browser Run limits → [ADR-0002](../docs/decisions/0002-cloudflare-primary-platform.md).
6. **Filters added**: A) needs ≥2 LLM providers (4 APIs), B) needs ≥2 infrastructure services (16), C) hard to copy by someone coding with AI on one provider (15). B ∩ C is a shortlist of 7 strong wedges.
7. **Pricing**: first a 5-plan credit model, then the owner asked for exactly **LITE / PRO / MAX** with **chosen benefits and gacha** on purchase → [ADR-0004](../docs/decisions/0004-three-plans-benefits-gacha.md). A rules/legal panel for the gacha was added and then **removed at the owner's request**.
8. **Stack set by the owner**: Rust backend, Next.js frontend, TypeScript for everything else → [ADR-0005](../docs/decisions/0005-stack-rust-backend-nextjs-frontend.md).
9. **Payments**: owner has no US company (no Stripe). Polar chosen as primary merchant of record, Dodo as backup, plus direct stablecoins → [ADR-0011](../docs/decisions/0011-payments-polar-and-stablecoins.md) (Proposed).
10. **Repo bootstrapped** with SRS, ADRs, catalog, pricing config, memory, skills, AGENTS.md, CLAUDE.md and README. No application code yet.

An abandoned experiment: a Rust CPU CREATE2/vanity miner was started outside this repo and stopped at the owner's request; nothing from it is in the repo.
11. **2026-12-05, design kickoff.** The owner asked for design before code, then set: agent-first ("easy for agent first"), MCP and LLM search early, international market in English, and "AI-first: agents use the service, humans watch and pay" → [ADR-0012](../docs/decisions/0012-agent-first-mcp-and-llm-search.md), [ADR-0013](../docs/decisions/0013-international-market-english-first.md). A first UI on the Gumpbox console design system was rejected as the wrong taste; the working direction is a dark developer-tool look on the UI canvas (`docs/design/README.md`). Copy follows the `gumpbox-wording` skill from gumpbox-hq. Phase 0 technical design and the agent-connect/OAuth design are in `docs/design/`.
