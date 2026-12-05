# ADR-013 · International market, English-first product

- Status: Accepted
- Date: 2026-12-05

## Context
The first design assumed Vietnamese-first UI copy. On 2026-12-05 the owner said the product targets the international market, and rejected a first UI draft built on the Gumpbox console design system (yellow, Binance-style) as the wrong taste for this product.

## Decision
- Product UI, docs, API messages, emails and SDK are **English-first**. Vietnamese is an optional locale later, not the default.
- The API platform has **its own visual identity**, separate from the Gumpbox console design system. After two rejected drafts (console design system; dark terminal look, "kỳ cục"), the working direction is a standard SaaS site: light pages, Geist + Geist Mono, black primary buttons, a lime brand mark; the pricing hero and the Draws page are dark, with layout patterns taken from Tripo Studio (owner reference). It lives on the UI canvas linked from `governance/product/design/README.md` until the owner approves it.
- The site has the usual SaaS parts: nav, home, pricing, docs, blog/changelog, legal pages, sign in, account settings, billing.
- In the UI, gacha pulls are called **draws** ("Draw ×1", "Draws left").
- Catalog and pricing config get English display fields (`name_en`/`summary_en`, plan and benefit names in English). Existing `*_vi` fields stay for the Vietnamese locale.

## Consequences
- FR-UI-5 changes: English is the default for all visitors.
- `apis.json`, `benefits.json`, `gacha.json`, `credit-tiers.json` need English names; `pnpm config:check` should require them.
- AGENTS.md convention "product UI copy Vietnamese-first" is replaced by English-first. Talking to the owner stays in Vietnamese.
