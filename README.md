<div align="center">

<img alt="Fnchain" src="packages/design-system/brand/fnchain-lockup-light.svg" width="360">

### Open-source blockchain APIs that work like functions.
**Input in, output out.** Decode, build, quote, verify and render across five chains. You host it yourself.

<p>
  <img alt="License" src="https://img.shields.io/badge/license-MIT-2bc4a8?style=flat-square">
  <img alt="Self-hosted" src="https://img.shields.io/badge/hosting-self--hosted-0f1b1e?style=flat-square">
  <img alt="Backend" src="https://img.shields.io/badge/backend-Rust-b7410e?style=flat-square&logo=rust&logoColor=white">
  <img alt="Frontend" src="https://img.shields.io/badge/frontend-Next.js-000000?style=flat-square&logo=nextdotjs&logoColor=white">
  <img alt="Runtime" src="https://img.shields.io/badge/runs%20on-Cloudflare%20Workers-f38020?style=flat-square&logo=cloudflare&logoColor=white">
  <img alt="APIs" src="https://img.shields.io/badge/APIs-99-4fb3e8?style=flat-square">
</p>

<p>
  <img alt="EVM" src="https://img.shields.io/badge/EVM-29-627eea?style=flat-square&logo=ethereum&logoColor=white">
  <img alt="Solana" src="https://img.shields.io/badge/Solana-25-9945ff?style=flat-square&logo=solana&logoColor=white">
  <img alt="Sui" src="https://img.shields.io/badge/Sui-11-4da2ff?style=flat-square">
  <img alt="TON" src="https://img.shields.io/badge/TON-9-0098ea?style=flat-square">
  <img alt="Bitcoin" src="https://img.shields.io/badge/Bitcoin-3-f7931a?style=flat-square&logo=bitcoin&logoColor=white">
  <img alt="Multi-chain" src="https://img.shields.io/badge/multi--chain-22-10223a?style=flat-square">
</p>

[Self-host guide](docs/self-host.md) · [Context](governance/context.md) · [Catalog](packages/catalog/README.md) · [SRS](governance/product/specs/SRS.md) · [ADRs](governance/adrs/README.md) · [Pricing config](packages/pricing) · [Rules for agents](CLAUDE.md)

</div>

---

## Why

Every crypto team rewrites the same plumbing: decoding Borsh accounts, squeezing Solana transactions under 1232 bytes, computing TON forward fees, matching a CLMM quote to the last lamport, rendering a PnL card for Telegram. It's slow, it's easy to get wrong, and it's not their product.

Fnchain turns each of those jobs into **one HTTP call** on a deployment you run:

```http
POST /v1/solana/tx/decode
{ "tx": "AQAB...", "encoding": "base64" }
```
```json
{
  "summary": "Swap 1.5 SOL for 212.4 USDC on Jupiter",
  "instructions": [{ "program": "JUP6…", "name": "route", "args": { } }],
  "fee_lamports": "5000"
}
```

No datasets, no black-box scores, no keys. **Pure functions**: the same input always gives the same output, and no private key ever goes in.

## Open source, source-only

Fnchain is released under the [MIT licence](LICENSE) as **source-only** software: there is no hosted service, no sales and no support promise. You run it on your own Cloudflare account (Workers Free works) and, for the heavier engines, your own VPS. Billing is **off by default**, so every call on your deployment is free and unmetered.

```bash
git clone https://github.com/Snapfzz/fnchain && cd fnchain
bun install
cp deploy/example.json deploy/local.json   # your hosts and Cloudflare ids
bun scripts/deploy.ts                      # build, migrate and deploy every Worker
```

**[Read the self-host guide](docs/self-host.md)** for prerequisites, Cloudflare setup, the deploy config, secrets, the optional VPS engine host and running everything locally with `scripts/dev.ts`.

## What's inside

| Group | Examples | Used for |
|---|---|---|
| 🧾 **Transactions that land** | intent → unsigned tx on 5 chains, Solana v0 optimizer (ALT + CU + priority fee), TON payouts, Sui PTB | A failed tx is a lost customer |
| 📈 **Trading math** | AMM quotes for Uniswap, Curve, Raydium, Orca, Meteora DLMM, pump.fun, STON.fi, Cetus; split routing | Bots and agents call it before every trade |
| 🗂️ **Accounting & money ops** | exchange CSV → ledger → tax report, reconciliation, invoices and statements as PDF | Yearly, sticky, compliance-driven |
| 🔐 **Login & crypto** | SIWE / SIWS / `ton_proof` / Sui multi-scheme verify, **zkLogin prover**, timelock, VRF | Every login is a call |
| 🖼️ **Images that spread** | PnL cards, chart images, launch cards, flow diagrams | Growth for exchanges and Telegram bots |
| 🔍 **Readable data** | tx / calldata / account / BOC / BCS decoders, address conversion, PDA & jetton wallet derivation | Huge volume; the agent on-ramp |
| 🪂 **Distribution** | Merkle airdrops, cNFT tree config, generative NFT render, Walrus / IPFS packaging | High-ticket launch jobs |
| 🛠️ **Dev time savers** | ABI / IDL → SDK, compile, decompile, verify, storage & IDL diffs | Hours of glue code gone |
| 💎 **Addresses & identity** | split-key vanity, CREATE2 / CREATE3 salts, Uniswap v4 hook addresses | Brand and gas savings |
| 🧪 **Simulation** | EVM / SVM / TVM as a function | Run a VM without a node |

**23 "gold mine" APIs** (high demand, under 100 ms) ship first. Full list with endpoints, tiers and runtimes: **[packages/catalog](packages/catalog/README.md)**. Interactive explorer: open [`packages/catalog/explorer.html`](packages/catalog/explorer.html) in a browser.

## Billing (off by default)

The commercial code stays in the repository so it can be revived: credits, three plans (LITE, PRO, MAX) with benefits and gacha pulls, Polar checkout, top-ups and a free jackpot. It is off unless the deploy config sets `"billing": { "enabled": true }` ([ADR-054](governance/adrs/ADR-054-self-hosted-deploy-config-and-billing-off.md)). The numbers live in [`packages/pricing/`](packages/pricing).

## Architecture

```mermaid
flowchart LR
  APP[Apps & SDK] -->|API key| GW
  AGENT[AI agents] -->|MCP · x402| GW
  subgraph Cloudflare
    GW[gateway · Rust] -- lease --> DO[(AccountDO<br/>live balance cache)]
    GW -- 1 raw event per request --> RAW[(raw_events<br/>Basin Pipelines → R2)]
    GW --> CH[chain Workers · Rust/WASM]
    GW --> JOBS[[jobs · Queues + R2]]
    JOBS --> CT[Containers]
    IX[indexer · every minute] --> RAW
    IX --> LEDGER[(D1 ledger<br/>record)]
    IX --> DO
    IX --> READ[(D1 read shards)]
    WEB[Next.js · dashboard · docs] --> READ
  end
  CH --> RPC[(RPC providers)]
  JOBS --> GPU[External GPU]
```

- **One Worker per module**, written in Rust (`workers-rs`). Chain Workers are stateless.
- **Metering:** each request writes one raw event, which the indexer aggregates every minute. With billing on, the gateway admits requests from credit leases and a failed call costs nothing; with billing off (the default) calls are free and unmetered.
- **Data:** D1 is the record for users, keys, invoices and the credit ledger. The AccountDO is a cache that can be rebuilt. Chain data is stored on R2 as Parquet.
- **Runtimes:** revm in Workers. LiteSVM, solc and the TON emulator in Containers. No self-hosted nodes at launch.

Details: [architecture](governance/product/design/architecture.md) · [SRS](governance/product/specs/SRS.md) · [ADR-014](governance/adrs/ADR-014-workers-per-module-and-split-data-stores.md) to [ADR-017](governance/adrs/ADR-017-chain-runtimes-and-self-hosted-nodes.md)

## Principles

- **Functions, not datasets.** No labels, no detection scores. ([ADR-001](governance/adrs/ADR-001-functional-apis-only.md))
- **Never your keys.** Unsigned transactions out, split-key vanity, nothing secret in. ([ADR-006](governance/adrs/ADR-006-non-custodial-no-private-keys.md))
- **Exact to the last unit.** Golden vectors for every API; quotes match on-chain to the wei and lamport.
- **Yours to run.** MIT licensed, self-hosted, no lock-in.

## Status

The platform and the live EVM, Solana and multi-chain APIs are built; the rest of the catalog is planned. Commercial launch was dropped ([DEC-079](governance/decisions/DEC-079-fnchain-open-source-source-only-mit.md)); the project continues as open source.

## Repository

Same layout as Gumpbox/gumpbox-hq ([ADR-018](governance/adrs/ADR-018-repo-layout-mirrors-gumpbox-hq.md)).

```text
fnchain/
├── CLAUDE.md · AGENTS.md         rules every agent loads (AGENTS.md points to CLAUDE.md)
├── LICENSE · CONTRIBUTING.md · SECURITY.md
├── docs/self-host.md             run Fnchain on your own Cloudflare account
├── deploy/                       example.json (template), zone.json; your deploy/local.json is gitignored
├── package.json · bun.lock       bun workspace root
├── commitlint.config.ts          Conventional Commits, checked in CI
├── .claude/skills/               playbooks: add-api, add-chain, catalog-update, pricing-config, write-adr, update-memory
├── governance/
│   ├── context.md                one-page summary: read first
│   ├── glossary.md
│   ├── adrs/                     ADR-### architecture and product decisions
│   ├── decisions/                DEC-### founder decisions and open questions
│   ├── memory/                   MEM-### facts and lessons
│   ├── product/specs/            SRS
│   ├── product/design/           architecture, Phase 0 design, agent connect, UI
│   └── archive/
└── packages/                      one package per business domain (ADR-019)
    ├── catalog/                  @fnchain/catalog: apis.json, generated table, explorer
    ├── pricing/                  @fnchain/pricing: plans, tiers, benefits, gacha, promotions
    ├── contracts/                @fnchain/contracts: ABIs, IDLs, addresses, test contracts (ADR-051)
    └── design-system/            @fnchain/design-system: brand marks
```

Platform domains: `gateway`, `identity`, `billing`, `usage`, `jobs`, `agents`, `security`, `feedback`, `host`, `web`, `cli`. API domains: `evm`, `solana`, `ton`, `sui`, `bitcoin`, `util`.

Each domain package holds its own pure Rust `core/`, its `workers/`, its `containers/`, its `migrations/` and its golden `vectors/`. One folder per domain keeps debugging in one place.

```bash
bun install
```
```bash
bun run catalog:build   # regenerate the catalog table from apis.json
bun run catalog:check   # fail if it is stale
bun run config:check    # validate pricing config
bun run contracts:check # fail if the contracts index is stale
```

### Where things moved (2026-12-05)

| Old path | New path |
|---|---|
| `docs/decisions/NNNN-*.md` | `governance/adrs/ADR-NNN-*.md` |
| `docs/srs/SRS.md` | `governance/product/specs/SRS.md` |
| `docs/design/*.md` | `governance/product/design/*.md` |
| `docs/design/brand/` | `packages/design-system/brand/` |
| `docs/catalog/` | `packages/catalog/` |
| `config/pricing/` | `packages/pricing/` |
| `scripts/build-catalog.ts` | `packages/catalog/scripts/build.ts` |
| `scripts/check-config.ts` | `packages/pricing/scripts/check.ts` |
| `memory/learnings.md` | `governance/memory/MEM-001` … `MEM-014` |
| `memory/open-questions.md` | `governance/decisions/DEC-001` … `DEC-014` (Open) |
| `memory/owner-preferences.md`, `memory/README.md` | `governance/context.md` |
| `memory/glossary.md` | `governance/glossary.md` |
| `memory/project-history.md` | `governance/archive/project-history.md` |
| `AGENTS.md` (rules) | `CLAUDE.md`; `AGENTS.md` now points to it |

### Where things moved (2026-12-07)

| Old path | New path |
|---|---|
| `packages/evm/testdata/` | `packages/contracts/evm/fixtures/` |
| addresses, ABI fragments, hook flags and well-known signatures in `packages/evm/core/src/{batch,userop,fee,sig,abi,hook,decompile}.rs` | `packages/contracts/evm/<id>/meta.json`, `abi.json`, `evm/signatures.json`, read through the `fnchain-contracts` crate |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md); report security problems privately as described in [SECURITY.md](SECURITY.md). Start with [CLAUDE.md](CLAUDE.md) and [governance/context.md](governance/context.md). Every API begins as an entry in [`apis.json`](packages/catalog/apis.json) and ships with golden test vectors. Decisions go in [`governance/adrs/`](governance/adrs/README.md) and [`governance/decisions/`](governance/decisions).

## License

[MIT](LICENSE) © 2026 Fnchain contributors.
