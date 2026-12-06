# ADR-018 · Repository layout mirrors gumpbox-hq

- Status: Accepted. The code folders under `packages/` are superseded by [ADR-019](ADR-019-packages-by-domain.md) (split by domain).
- Date: 2026-12-05
- Supersedes:
  - the folder layout in [ADR-009](ADR-009-monorepo-layout-chain-modules.md); its rule of one crate and one Worker per chain stands;
  - the pnpm workspace in [ADR-005](ADR-005-stack-rust-backend-nextjs-frontend.md) and the `pnpm` commands in ADR-010 and ADR-013 (now `bun run`).

## Context
The owner decided on 2026-12-05 ([DEC-018](../decisions/DEC-018-repo-layout-like-gumpbox-hq.md)) that this repo must use the same layout as Gumpbox/gumpbox-hq (DEC-059 there):
- records and plans live in `governance/` as numbered chains;
- everything that is built or run lives in `packages/` as a bun workspace;
- rules for agents live in `CLAUDE.md`, and `AGENTS.md` points to it.

Before this change, the repo used:
- `docs/` (SRS, ADRs, catalog, design), `config/pricing/`, `memory/` (free-form notes) and `scripts/`;
- pnpm with Node type stripping.

No application code existed yet.

## Decision
1. **Layout:**
   ```
   CLAUDE.md  AGENTS.md  README.md   rules (AGENTS.md points to CLAUDE.md); README has the old → new path map
   package.json  bun.lock            bun workspace root ("workspaces": ["packages/*"])
   commitlint.config.ts              Conventional Commits, checked in CI
   .claude/skills/                   playbooks
   .github/workflows/ci.yml          commitlint, catalog and pricing checks
   governance/
     context.md                      one-page summary: what this is, state, founder preferences, chain heads
     glossary.md                     terms
     adrs/                           ADR-###-slug.md
     decisions/                      DEC-###-slug.md: founder decisions and open questions (Status: Open)
     memory/                         MEM-###-slug.md: one fact or lesson per note
     product/specs/                  SRS
     product/design/                 architecture, Phase 0 design, agent connect, UI notes
     archive/                        history
   packages/
     catalog/                        @gumpbox-api/catalog: apis.json, generated README, explorer
     pricing/                        @gumpbox-api/pricing: plans, tiers, benefits, gacha, promotions
     design-system/                  @gumpbox-api/design-system: brand marks
     web/  sdk-ts/                   Next.js app, TypeScript SDK (Phase 0+)
     workers/<name>/                 Rust Workers: gateway, mcp, auth, account, billing, indexer, read, jobs, chain-*, util
     crates/<name>/                  pure Rust: core, evm, solana, ton, sui, bitcoin, render, rpc
     containers/<name>/              Rust services that wrap toolchains
   ```
2. **Tooling:**
   - bun 1.4.4 replaces pnpm and Node type stripping; bun runs `.ts` directly.
   - TypeScript packages have a `package.json` named `@gumpbox-api/<name>`, `"private": true`.
   - Rust folders have no `package.json`, so bun skips them (checked 2026-12-05).
   - The root `Cargo.toml` will list `packages/workers/*`, `packages/crates/*` and `packages/containers/*`.
3. **Records:**
   - ADRs are numbered `ADR-###`; DEC and MEM follow gumpbox-hq.
   - From now on, records are not rewritten; a change is a new record that supersedes the old one.
   - Living docs (`context.md`, `glossary.md`, READMEs, specs and design docs) are edited in place.
4. **Commits:** Conventional Commits, checked by commitlint in CI.
   - Scopes: `adr`, `dec`, `mem`, `context`, `rules`, `repo`, `spec`, `design`, `ci`, plus one per package (`catalog`, `pricing`, `design-system`, …).

## Consequences
- Agents moving between gumpbox-hq and this repo find the same structure and record format.
- Old paths change. `README.md` lists every move. Links inside moved files were rewritten to the new paths.
- `memory/` notes became numbered records:
  - `learnings.md` → MEM-001 to MEM-014;
  - `open-questions.md` → DEC-001 to DEC-014 (Open);
  - `owner-preferences.md` → `governance/context.md`.
- Commands: `bun install`, then `bun run catalog:build`, `bun run catalog:check`, `bun run config:check`.
