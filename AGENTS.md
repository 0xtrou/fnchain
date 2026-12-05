# AGENTS.md

Guide for any coding agent (Claude Code, Codex, Cursor, others) working in this repository. Humans welcome too.

## What this is
**Gumpbox API Platform**: a crypto API-as-a-service made of many small, pure **functional APIs** (input → output) across EVM, Solana, TON, Sui and Bitcoin, sold with credits under three plans (LITE / PRO / MAX) that include chosen benefits and gacha pulls. Runs on Cloudflare.

**Current state:** design complete, **no application code yet**. Phase 0 (foundation) in the [SRS](docs/srs/SRS.md#7-release-plan) is the next work.

## Read before you start
1. [`memory/owner-preferences.md`](memory/owner-preferences.md) — what the owner wants and has rejected. **Every session.**
2. [`docs/srs/SRS.md`](docs/srs/SRS.md) — requirements with stable IDs (`FR-*`, `NFR-*`).
3. [`docs/design/`](docs/design/README.md) — Phase 0 technical design and UI direction.
4. [`docs/decisions/`](docs/decisions/README.md) — ADRs. Don't contradict an Accepted ADR without writing a new one.
5. [`docs/catalog/apis.json`](docs/catalog/apis.json) — every API (id, endpoint, tier, runtime). Human view: [`docs/catalog/README.md`](docs/catalog/README.md).
6. [`config/pricing/`](config/pricing) — plans, credit tiers, benefits, gacha.
7. [`memory/open-questions.md`](memory/open-questions.md) — don't guess these; ask the owner.

## Hard rules
1. **Stack** ([ADR-0005](docs/decisions/0005-stack-rust-backend-nextjs-frontend.md)): backend code is **Rust** (`workers-rs` on Cloudflare, Rust containers). Frontend is **Next.js** (TypeScript). Everything else is **TypeScript** — no `.js`/`.mjs` files.
2. **Functional APIs only** ([ADR-0001](docs/decisions/0001-functional-apis-only.md)): no detection, labelling, risk scores or data moats.
3. **No private keys, ever** ([ADR-0006](docs/decisions/0006-non-custodial-no-private-keys.md)): never accept, generate, store or log keys, seeds or mnemonics. Return unsigned transactions.
4. **Catalog first** ([ADR-0010](docs/decisions/0010-catalog-and-config-as-source-of-truth.md)): an API must exist in `apis.json` before code. Prices, credits, odds come from `config/pricing/*.json` — never hard-code them.
5. **Exactly three plans** ([ADR-0004](docs/decisions/0004-three-plans-benefits-gacha.md)). Gacha rolls on the server. No extra rules/legal text in the gacha UI.
6. **Money as integers** in the smallest unit (wei, lamports, nanoton, MIST, sats), serialized as strings. No floats.
7. **Golden vectors** for every API before merging (FR-API-4).
8. **Cloudflare limits** ([ADR-0002](docs/decisions/0002-cloudflare-primary-platform.md)): 128 MB memory, 1 s startup, 5 min CPU max. Keep chain logic split per Worker.

## Repository layout (target — create as you build)
```
apps/web/            Next.js app: dashboard, docs, pricing (TypeScript)
workers/gateway/     Rust Worker: auth, credits, rate limit, routing, jobs API, x402
workers/chain-*/     Rust Workers per chain: evm, solana, ton, sui, bitcoin; util for chain-agnostic APIs
workers/jobs/        Rust: queue consumers, Workflows
workers/mcp/         Rust: MCP server
crates/core|evm|solana|ton|sui|bitcoin|render|rpc   pure Rust logic (wasm-compatible)
containers/*         Rust services wrapping toolchains (solc, Anchor, Move, Tact, ffmpeg, prover)
packages/sdk-ts/     generated TypeScript SDK
config/pricing/      pricing JSON (source of truth)
docs/                SRS, ADRs, catalog
memory/              project memory for agents
scripts/             TypeScript tooling (run with Node type stripping)
.claude/skills/      task playbooks (usable by any agent: plain Markdown)
```
Existing today: `config/`, `docs/`, `memory/`, `scripts/`, `.claude/skills/`, `package.json`.

## Commands
```bash
pnpm catalog:build    # regenerate docs/catalog/README.md from apis.json
pnpm catalog:check    # CI: fail if the catalog README is stale
pnpm config:check     # validate pricing config against itself and the catalog
```
Once code exists (keep these names when you set them up):
```bash
cargo fmt --all && cargo clippy --all-targets -- -D warnings && cargo test --workspace
cargo build -p <worker> --target wasm32-unknown-unknown --release
pnpm -r typecheck && pnpm -r lint && pnpm -r test
pnpm --filter web dev
npx wrangler dev        # inside a workers/* crate
```
Requires Node ≥ 22.6, pnpm 10, Rust stable with the `wasm32-unknown-unknown` target.

## Playbooks (`.claude/skills/`)
| Task | Playbook |
|---|---|
| Implement an API | [`add-api`](.claude/skills/add-api/SKILL.md) |
| Support a new chain | [`add-chain`](.claude/skills/add-chain/SKILL.md) |
| Change the API list | [`catalog-update`](.claude/skills/catalog-update/SKILL.md) |
| Change plans, credits, benefits, gacha | [`pricing-config`](.claude/skills/pricing-config/SKILL.md) |
| Record a decision | [`write-adr`](.claude/skills/write-adr/SKILL.md) |
| Before finishing a session | [`update-memory`](.claude/skills/update-memory/SKILL.md) |

## Conventions
- Rust: edition 2024, `thiserror` for errors in crates, one `ApiError` mapped to the FR-GW-5 JSON shape at the Worker edge. No `unwrap()` outside tests.
- API ids: `<chain>.<area>.<action>`; routes exactly as in the catalog `endpoint`.
- TypeScript: `strict: true`, ESM, no `any` without a comment explaining why.
- Commits: Conventional Commits (`feat(solana): add tx decode`), reference requirement IDs when relevant (`FR-CR-3`).
- Branches: `feat/<area>-<short>`; small PRs, one API or one platform feature each.
- Docs: English in the repo. Product UI copy is English-first ([ADR-0013](docs/decisions/0013-international-market-english-first.md)) and follows the `gumpbox-wording` skill in gumpbox-hq (DEC-037): plain SaaS words, no hype, short sentence-case labels.

## When you finish
- Tests, `pnpm catalog:check`, `pnpm config:check` pass.
- New decisions → ADR. New facts → `memory/learnings.md`. Open questions → `memory/open-questions.md`.
- Talk to the owner in Vietnamese (they are "anh"; you are "em"), concisely.
