# Architecture Decision Records

Short records of decisions that shape the platform. Read them before changing anything they cover. To add one, follow [`/.claude/skills/write-adr/SKILL.md`](../../.claude/skills/write-adr/SKILL.md).

| # | Decision | Status |
|---|---|---|
| [0001](0001-functional-apis-only.md) | Sell pure functional APIs only; no detection, labels or data moats | Accepted |
| [0002](0002-cloudflare-primary-platform.md) | Cloudflare is the primary platform; GPU work runs outside | Accepted |
| [0003](0003-credit-unit-and-compute-tiers.md) | One credit unit, priced by compute tier | Accepted |
| [0004](0004-three-plans-benefits-gacha.md) | Exactly three plans (LITE/PRO/MAX) with chosen benefits and gacha | Accepted |
| [0005](0005-stack-rust-backend-nextjs-frontend.md) | Rust backend, Next.js frontend, TypeScript for everything else | Accepted |
| [0006](0006-non-custodial-no-private-keys.md) | Never touch private keys or custody funds | Accepted |
| [0007](0007-async-jobs-and-gpu.md) | Async jobs on Queues/Workflows/Containers; quoted GPU jobs | Accepted |
| [0008](0008-agent-channel-mcp-x402.md) | Agents reach us through MCP and x402 | Superseded by 0012 |
| [0009](0009-monorepo-layout-chain-modules.md) | Monorepo with one crate and one Worker per chain | Accepted |
| [0010](0010-catalog-and-config-as-source-of-truth.md) | `apis.json` and `config/pricing` are the source of truth | Accepted |
| [0011](0011-payments-polar-and-stablecoins.md) | Payments through Polar (merchant of record) plus direct stablecoins | Proposed |
| [0015](0015-usage-billing-from-raw-events.md) | Usage billing from raw events: raw log per request, leases for admission, indexer aggregates and settles | Accepted |
| [0012](0012-agent-first-mcp-and-llm-search.md) | Agent-first: MCP and LLM search ship with the MVP | Accepted |
| [0013](0013-international-market-english-first.md) | International market, English-first product with its own look | Accepted |
| [0014](0014-workers-per-module-and-split-data-stores.md) | One Worker per module; split write stores (accounts, indexing) and read path | Proposed |
| [0016](0016-data-placement-d1-records-r2-chain-data.md) | Data placement: D1 is the record for user and transactional data (sharded ledger); R2 Parquet for chain data; VPS DBs on local disk | Accepted |
| [0017](0017-chain-runtimes-and-self-hosted-nodes.md) | Chain runtimes (revm, LiteSVM, official TON emulator, Sui gRPC, rust-bitcoin); no self-hosted full nodes except Bitcoin; VPS runs stream indexers | Proposed |

Template:

```md
# NNNN. Title

- Status: Proposed | Accepted | Superseded by NNNN
- Date: YYYY-MM-DD

## Context
## Decision
## Consequences
```
