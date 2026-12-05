# 0013. International market, English-first product

- Status: Accepted
- Date: 2026-12-05

## Context
The first design assumed Vietnamese-first UI copy. On 2026-12-05 the owner said the product targets the international market, and rejected a first UI draft built on the Gumpbox console design system (yellow, Binance-style) as the wrong taste for this product.

## Decision
- Product UI, docs, API messages, emails and SDK are **English-first**. Vietnamese is an optional locale later, not the default.
- The API platform has **its own visual identity**, separate from the Gumpbox console design system: a developer-tool look (dark default, Geist + Geist Mono, one accent colour). The working direction lives on the UI design canvas linked from `docs/design/README.md` until the owner approves it.
- Catalog and pricing config get English display fields (`name_en`/`summary_en`, plan and benefit names in English). Existing `*_vi` fields stay for the Vietnamese locale.

## Consequences
- FR-UI-5 changes: English is the default for all visitors.
- `apis.json`, `benefits.json`, `gacha.json`, `credit-tiers.json` need English names; `pnpm config:check` should require them.
- AGENTS.md convention "product UI copy Vietnamese-first" is replaced by English-first. Talking to the owner stays in Vietnamese.
