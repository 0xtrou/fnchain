# ADR-010 · Catalog and pricing config are the source of truth

- Status: Accepted
- Date: 2026-12-03

## Context
The API list, tiers, prices, benefits and gacha odds appear in the gateway, MCP server, docs, SDK and website. Copies drift.

## Decision
- `packages/catalog/apis.json` is the only list of APIs (id, endpoint, chain, group, volume, compute, tier, runtime, dependencies, hard-to-copy reason).
- `packages/pricing/*.json` holds every commercial number.
- Rust loads both at build time (`include_str!` + `serde`), Next.js imports them at build time, `packages/catalog/README.md` is generated (`pnpm catalog:build`), and `pnpm config:check` validates cross-references.
- `packages/catalog/explorer.html` is a design-time snapshot for humans; it is not read by code.

## Consequences
- Adding or repricing an API is a data change plus implementation, never a hunt through code.
- CI must run `pnpm catalog:check` and `pnpm config:check`.
