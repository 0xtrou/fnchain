# Open questions

Resolve with the owner, then record the answer in an ADR and move it to "Resolved".

| ID | Question | Notes |
|---|---|---|
| Q-1 | Will Polar approve the account for this business, and in which entity's name (individual or Vietnamese company)? | Payouts to Vietnam are listed in Polar's docs. See ADR-0011. |
| Q-2 | Product domain and brand: `api.gumpbox.com`? Name of the product inside Gumpbox? | Needed for keys (`gbx_` prefix assumed), docs, emails. |
| Q-3 | External GPU provider for vanity/CREATE2/ZK jobs: RunPod, Vast.ai, Modal or other? | Needs an API, per-second billing, and payout/billing that works without a US company. |
| Q-4 | Which RPC providers per chain (two each)? | Budget about $500–1,500/month at launch. |
| Q-5 | Auth for the dashboard: email magic link, passkeys, wallet sign-in (SIWE/SIWS), or all? | Wallet sign-in would reuse our own verify APIs. |
| Q-6 | Does the zkLogin prover fit in a 4 vCPU / 12 GiB Cloudflare container with acceptable latency? | Measure before promising the Sui Login benefit. |
| Q-7 | Final prices, credit amounts and gacha odds after beta cost measurements. | All live in `config/pricing/`. |
| Q-8 | License for this repository (private, source-available, MIT for the SDK only?). | README shows "TBD". |
| Q-9 | Approve the UI direction (light SaaS site, dark pricing hero and Draws page, Tripo-style pricing) on the design canvas? | Link in `docs/design/README.md`. |
| Q-10 | Agent trial: may an agent create a trial account by itself (`gumpbox init --agent`, test credits, a person claims it within 72 h)? Credit amount? | Pattern from Helius and Neon. Shown on the CLI flow artboard. |
| Q-11 | The MCP OAuth authorization server has no Rust library on Workers. Write it in Rust (`workers/auth`, recommended) or allow `workers-oauth-provider` (TypeScript) as an exception to ADR-0005? | Requirements in `docs/design/agent-connect-oauth.md`. API-key auth works from day one either way. |
| Q-13 | Default daily spend limit per agent on the consent screen ($5.00 drawn)? | Shown on the MCP and Connect artboards. |
| Q-12 | Jobs: Cloudflare Workflows has no Rust API. Jobs on Queues + DO alarms in Rust, or a thin TS Workflow? | Needed before Phase 2 (ADR-0007). |
| Q-14 | Year-end sale decided (55% off yearly, 35% off monthly, in `config/pricing/promotions.json`). Assumed, please confirm: runs 15 Dec 2026 – 5 Jan 2027; the monthly price lasts 3 months; 55% is off the monthly list price and replaces the 20% annual discount; new plans and upgrades only. | Before 15 Dec 2026. |
| Q-15 | Approve the data architecture (ADR-0014, `docs/design/architecture.md`): Workers per module; accounts in D1 `core` + sharded D1 `ledger` (ADR-0016) with AccountDO as cache; Basin Pipelines + Analytics Engine for indexing; CQRS read shards in D1. OK to add a thin TypeScript ingest Worker if Basin Pipelines over HTTP from Rust costs too much? | Before Phase 0 PR 4 (D1 migrations). |

| Q-16 | Approve chain runtimes and hosting (ADR-0017): revm in Workers; LiteSVM, solc, TON emulator and Move/Solana toolchains in Containers; no self-hosted Ethereum/Solana/Sui/TON nodes; the VPS runs stream indexers and a Bitcoin node. Can the VPS get about 1 TB of disk (Bitcoin full node + electrs)? | Before Phase 1 (first chain APIs). |

## Resolved
- Market and language → ADR-0013 (international, English-first). Agent-first, MCP and search in Phase 1 → ADR-0012.
- Stack → ADR-0005. Plans → ADR-0004. Payments direction → ADR-0011 (pending Q-1).
