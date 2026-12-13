# Fnchain — agent rules (CLAUDE.md)

> Every agent working in this repo (Claude Code, Codex, Cursor, others) follows these rules. [`AGENTS.md`](./AGENTS.md) points here so there is one copy. The layout matches Gumpbox/gumpbox-hq ([ADR-018](governance/adrs/ADR-018-repo-layout-mirrors-gumpbox-hq.md)).

## 1. What this is
**Fnchain** is an open-source, self-hostable toolkit of many small, pure **functional blockchain APIs** (input → output) across EVM, Solana, TON, Sui and Bitcoin ([DEC-079](governance/decisions/DEC-079-fnchain-open-source-source-only-mit.md)).
- It is **source-only** under the [MIT licence](LICENSE): no hosted service, no sales, no support promise. People run it on their own Cloudflare account and, for heavy engines, their own VPS ([`docs/self-host.md`](docs/self-host.md)).
- Billing (credits, three plans LITE / PRO / MAX with benefits and gacha pulls, Polar checkout, the jackpot) stays in the code, **off by default** behind `billing.enabled` in the deploy config ([ADR-054](governance/adrs/ADR-054-self-hosted-deploy-config-and-billing-off.md)).
- It runs on Cloudflare.
- The name **Snapfzz belongs to a different business** (world models). Nothing in this repo may present itself as Snapfzz; old ADR, DEC and MEM records are history and keep the word.

**Current state:** the platform, the live EVM, Solana and multi-chain APIs, the web app, the MCP server and the CLI are built. There is no production deployment in this repository: deployment settings live in each operator's gitignored `deploy/local.json` (template: `deploy/example.json`). Never commit real domains, account or resource ids, product ids, analytics keys or hostnames.

## 2. Read before you start
1. [`governance/context.md`](governance/context.md): one page covering the state, the founder's preferences and the head of each chain. **Every session.**
2. Open decisions: `governance/decisions/DEC-*` with `Status: Open`. Don't guess these; ask the founder.
3. [`governance/product/specs/SRS.md`](governance/product/specs/SRS.md): requirements with stable IDs (`FR-*`, `NFR-*`).
4. [`governance/product/design/`](governance/product/design/README.md): architecture, the Phase 0 technical design, agent connect, UI direction.
5. [`governance/adrs/`](governance/adrs/README.md): don't contradict an Accepted ADR without writing a new one.
6. [`packages/catalog/apis.json`](packages/catalog/apis.json): every API (id, endpoint, tier, runtime).
7. [`packages/pricing/`](packages/pricing): plans, credit tiers, benefits, gacha, promotions.
8. `governance/memory/MEM-*`: facts and lessons. Search them before relying on a platform limit.

## 3. Hard rules
1. **Stack** ([ADR-005](governance/adrs/ADR-005-stack-rust-backend-nextjs-frontend.md)):
   - backend code is **Rust**: `workers-rs` on Cloudflare, Rust containers;
   - the frontend is **Next.js** (TypeScript);
   - everything else is **TypeScript**, run with bun. No `.js`/`.mjs` files;
   - one exception: `packages/admin` is an Odoo addon in Python ([ADR-023](governance/adrs/ADR-023-admin-on-odoo.md)).
2. **Functional APIs only** ([ADR-001](governance/adrs/ADR-001-functional-apis-only.md)): no detection, labelling, risk scores or data moats.
3. **No private keys, ever** ([ADR-006](governance/adrs/ADR-006-non-custodial-no-private-keys.md)): never accept, generate, store or log keys, seeds or mnemonics. Return unsigned transactions.
4. **Catalog first** ([ADR-010](governance/adrs/ADR-010-catalog-and-config-as-source-of-truth.md)):
   - an API must exist in `apis.json` before it has code;
   - prices, credits and odds come from `packages/pricing/*.json`, never hard-coded.
5. **Exactly three plans** when billing is on ([ADR-004](governance/adrs/ADR-004-three-plans-benefits-gacha.md)). Gacha rolls on the server. No extra rules or legal text in the gacha UI.
6. **Money as integers** in the smallest unit (wei, lamports, nanoton, MIST, sats), serialized as strings. No floats.
7. **Golden vectors** for every API before merging (FR-API-4).
8. **Cloudflare limits** ([ADR-002](governance/adrs/ADR-002-cloudflare-primary-platform.md), MEM-001): 128 MB memory, 1 s startup, 5 min CPU max. Keep chain logic split per Worker.
9. **Billing** ([ADR-015](governance/adrs/ADR-015-usage-billing-from-raw-events.md), [ADR-016](governance/adrs/ADR-016-data-placement-d1-records-r2-chain-data.md)):
   - the only per-request write is one raw event;
   - D1 is the record for user and transactional data;
   - a failed call never costs credits;
   - with billing off (the default, ADR-054) calls are unmetered; every commercial entry point checks `BILLING_ENABLED` (Workers) or `BILLING_ENABLED` from `packages/web/lib/site.ts` (web).
10. For Cloudflare product limits or APIs, check the current Cloudflare docs before relying on numbers in this repo. Record what you verify as a MEM note.
11. **Errors have codes** ([ADR-020](governance/adrs/ADR-020-error-codes-and-docs-from-code.md)): declare every error a client can see with `errors!` in the crate that raises it. Build `ApiError` only from a registered code. Never rename or reuse a code.
12. **Docs come from code** (ADR-020): reference docs live in `packages/docs/generated/` and are written only by `bun run docs:build`. Never hand-edit generated files.
13. **Short files, no unfinished code** ([ADR-021](governance/adrs/ADR-021-local-release-gate.md)): no file of 1,000 lines or more (lock files such as `*.lock`, `*.lock.json`, generated docs and `apis.json` are exempt, see `scripts/check-lines.ts`), and no TODO/FIXME/XXX/HACK/TBD, "implement later", "fix later", "for now", `todo!()` or `unimplemented!()`. Finish the code or don't write it. The `pre-commit` hook enforces both.
14. **Release gate and pull requests** (ADR-021, [DEC-069](governance/decisions/DEC-069-merge-by-pr-and-commit-as-the-founder.md)): run `bun run gate` on your branch, then open a pull request. Agents never merge into or push to `main`; the founder approves and merges every PR. There is no production deployment in this repo (DEC-079): never touch any Cloudflare account, npm, Polar or VPS. Commits use the founder's identity from the repository git config and keep the agent's `Co-Authored-By:` trailer. Don't wait for CI ([DEC-071](governance/decisions/DEC-071-test-in-the-container-do-not-wait-for-ci.md)): run the gate and every test the change needs in your own container; CI is only a second opinion.
15. **API engine** ([ADR-027](governance/adrs/ADR-027-api-engine-factory-builder.md)): every API version is built with `Api::builder::<In, Out>(id, "MAJOR.MINOR.PATCH")` and registered in its domain's `engine()`. Workers serve the engine with `fnchain_shared_edge::serve::serve`; tests run `verify_vectors(&engine())`; `fnchain-docs` reads the engines. No hand-written dispatch.
16. **Versions** ([ADR-025](governance/adrs/ADR-025-api-versions-as-products.md)): each major is a product with its own catalog `versions` entry (tier, dates). At most three live majors. Minor and patch stay backward compatible; `docs:check` enforces it against `packages/docs/versions.lock.json`.
17. **Feedback URLs** ([ADR-026](governance/adrs/ADR-026-one-time-feedback-urls.md)): the gateway adds a one-time `X-Feedback-Url` to every response. Never put it in an API's output schema.
18. **Use notice** ([ADR-043](governance/adrs/ADR-043-visual-and-document-apis.md)): every image and document an API generates prints and returns the analytics, research and educational use notice, white label included (an invoice carries a shorter line saying it was prepared with Fnchain). They are never presented as legal records.

## 4. Layout
```
CLAUDE.md  AGENTS.md  README.md   rules (AGENTS.md points here); README has the old → new path map
LICENSE  CONTRIBUTING.md  SECURITY.md   MIT licence, how to contribute, private vulnerability reports
docs/self-host.md                 how to run Fnchain on your own Cloudflare account (DEC-079, ADR-054)
deploy/                           example.json (template with placeholders), zone.json; deploy/local.json is yours and gitignored
package.json  bun.lock            bun workspace root; run `bun install` here
commitlint.config.ts              Conventional Commits, checked by the release gate
Cargo.toml  rust-toolchain.toml  Rust workspace (packages/shared/*, packages/*/core, packages/*/workers/*)
.husky/  scripts/                 git hooks and the TypeScript checks they run (ADR-021)
.claude/skills/                   playbooks (below)
.github/workflows/ci.yml          the same checks on pull requests, as a second opinion
governance/                       everything that governs the product
  context.md  glossary.md         living docs: one-page summary, terms
  adrs/                           ADR-###: architecture and product decisions
  decisions/                      DEC-###: founder decisions and open questions
  memory/                         MEM-###: one fact or lesson per note
  product/specs/  product/design/ SRS; architecture and design docs
  archive/                        history
packages/                         one package per business domain (ADR-019): logic, Workers, containers, migrations, tests together
  gateway/  identity/  billing/  usage/  jobs/  agents/  security/  feedback/  host/   platform domains
  evm/  solana/  ton/  sui/  bitcoin/  util/             API domains, one per chain plus chain-agnostic
  catalog/  pricing/  contracts/  web/  cli/  design-system/   product data (contracts: ABIs, IDLs, addresses, ADR-051), site, CLI, brand (Fnchain mark, built by packages/web/scripts/build-brand.ts)
  docs/                                                  fnchain-docs generator, generated/ reference (ADR-020), versions.lock.json (ADR-025)
  shared/                                                core types, edge helpers, API engine (ADR-027), image rendering (ADR-043); no business logic
  admin/                                                 internal ERP and CRM (Odoo addon, ADR-023)
```
Records and plans go in `governance/`. Anything built, versioned or run goes in its domain package `packages/<domain>/`.

Inside a domain:
- `README.md`: what it owns;
- `core/`: pure Rust;
- `workers/<name>/`;
- `containers/<name>/`;
- `migrations/`;
- `vectors/`.
- errors: an `errors!` registry in `core/`; APIs: `pub fn engine() -> Engine` in `core/` (ADR-027).

Rules:
- A domain writes only its own stores.
- Workers deploy as `fnchain-<domain>-<worker>`.
- Every log line carries `domain`.

## 5. Chains (records)
- **ADR:** `governance/adrs/ADR-###-slug.md`, with context, decision and consequences. Index: [`governance/adrs/README.md`](governance/adrs/README.md).
- **DEC:** `governance/decisions/DEC-###-slug.md`, with status (Open / Decided / Superseded), question or decision, decided by, depends on and supersedes.
  - Only the founder decides.
  - Deciding an open item means writing a new DEC that supersedes it.
- **MEM:** `governance/memory/MEM-###-slug.md`: one durable fact or lesson, dated, with its source and related records.
- **Numbering:** next number = highest existing + 1, counting `main` and every open PR.
- **Records are not rewritten.** Supersede them with a new record. Living docs are edited in place:
  - `governance/context.md`, `glossary.md`;
  - READMEs;
  - `governance/product/**`.
- **Skills grow with the chains.** A new ADR, DEC or MEM that changes how agents work also updates the matching skill in the same PR.

## 6. Playbooks (`.claude/skills/`)
| Task | Playbook |
|---|---|
| Implement an API | [`add-api`](.claude/skills/add-api/SKILL.md) |
| Support a new chain | [`add-chain`](.claude/skills/add-chain/SKILL.md) |
| Change the API list | [`catalog-update`](.claude/skills/catalog-update/SKILL.md) |
| Change plans, credits, benefits, gacha, promotions | [`pricing-config`](.claude/skills/pricing-config/SKILL.md) |
| Record a decision | [`write-adr`](.claude/skills/write-adr/SKILL.md) |
| Before finishing a session | [`update-memory`](.claude/skills/update-memory/SKILL.md) |

Product copy follows the `gumpbox-wording` skill in gumpbox-hq (DEC-037 there): plain SaaS words, no hype, short sentence-case labels.

## 7. Commands
```bash
bun install             # once, at the root
bun run catalog:build   # regenerate packages/catalog/README.md from apis.json
bun run catalog:check   # CI: fail if the catalog README is stale
bun run config:check    # validate pricing config against itself and the catalog
bun run contracts:build # regenerate packages/contracts/index.json (ADR-051)
bun run contracts:check # fail if the contracts index is stale or a meta.json is wrong
bun run commitlint      # lint commits since origin/main
bun run docs:build      # regenerate packages/docs/generated from code
bun run docs:check      # fail if generated docs differ from the code
bun run lines:check     # no file of 1,000 lines or more
bun run comments:check  # no unfinished-code markers
bun run gate            # the full release gate, as run on merge into main
bun run version:check   # one version across the app (ADR-039)
bun run release         # plan the next app version; --apply tags v<version>, --publish ships the CLI
```
Code (keep these names):
```bash
cargo fmt --all && cargo clippy --all-targets -- -D warnings && cargo test --workspace
cargo build -p <worker> --target wasm32-unknown-unknown --release
bun run --filter '*' typecheck && bun run --filter '*' test
bun run --filter @fnchain/web dev
bunx wrangler dev       # inside packages/<domain>/workers/<name>
bun scripts/dev.ts      # the whole local stack (docs/self-host.md)
bun scripts/deploy.ts --config <path>   # an operator's own deploy (default deploy/local.json, ADR-054)
bun packages/web/scripts/build-brand.ts # render the brand PNGs from the SVG sources
```
Requires bun 1.4.4 and Rust stable with the `wasm32-unknown-unknown` target.

## 8. Conventions
- **Rust:**
  - edition 2024;
  - `thiserror` for errors in crates, and one `ApiError` mapped to the FR-GW-5 JSON shape at the Worker edge;
  - no `unwrap()` outside tests.
- **API ids:** `<chain>.<area>.<action>`. Routes exactly as in the catalog `endpoint`.
- **TypeScript:** `strict: true`, ESM, no `any` without a comment explaining why.
- **Commits:** Conventional Commits, enforced by commitlint (`type(scope): subject`, at most 100 characters).
  - Scopes: `adr`, `dec`, `mem`, `context`, `rules`, `repo`, `spec`, `design`, `ci`, and one per package (`catalog`, `pricing`, `design-system`, `gateway`, `solana`, …).
  - Reference requirement IDs when relevant (`FR-CR-3`).
  - Every commit ends with the agent's `Co-Authored-By:` trailer.
- **Branches:**
  - Never push to or merge into `main`. Work on a branch, run the gate, open a PR. The founder approves and merges (DEC-069).
  - Small PRs: one API or one platform feature each.
- **Docs:**
  - The repo is in English.
  - Product UI copy is English-first ([ADR-013](governance/adrs/ADR-013-international-market-english-first.md)).
- No secrets, keys, customer data, personal contact details or deployment identities (real domains, account or resource ids, product ids, analytics keys) in the repo. Domains come only from each operator's deploy config: use the `YOUR_DOMAIN` token and `<placeholder>` values in templates, relative paths (`/v1/evm/tx/decode`, `/docs`) in docs and copy, and `localhost` or `127.0.0.1` in tests. Never `example.com`.

## 9. Talking to the founder
- Reply in Vietnamese. The founder is "anh"; the agent is "em".
- Short and concrete, with one recommendation rather than a list of options.
- Start each session by reading `governance/context.md` and the open DECs. End it with the `update-memory` skill.

## 10. When you finish
- `bun run gate` passes: lines, comments, commitlint, catalog, pricing, fmt, clippy, tests and generated docs.
- You ran it in your container. Don't wait for CI (DEC-071).
- New decisions → ADR or DEC. New facts → MEM. Open questions → DEC with `Status: Open`. State changes → `governance/context.md`.
