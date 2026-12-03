<div align="center">

# Gumpbox API Platform

### Crypto APIs that work like functions.
**Input in, output out.** Decode, build, quote, verify and render across five chains, from one API.

<p>
  <img alt="Status" src="https://img.shields.io/badge/status-design%20complete-ff7a1a?style=flat-square">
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

[Catalog](docs/catalog/README.md) · [SRS](docs/srs/SRS.md) · [Decisions](docs/decisions/README.md) · [Pricing config](config/pricing) · [For agents](AGENTS.md)

</div>

---

## Why

Every crypto team rewrites the same plumbing: decoding Borsh accounts, squeezing Solana transactions under 1232 bytes, computing TON forward fees, matching a CLMM quote to the last lamport, rendering a PnL card for Telegram. It's slow, it's easy to get wrong, and it's not their product.

Gumpbox turns each of those jobs into **one HTTP call**:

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

No datasets, no black-box scores, no keys. **Pure functions**: the same input always gives the same output, and you never hand us a private key.

## What's inside

| Group | Examples | Why teams pay |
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

**23 "gold mine" APIs** (high demand, under 100 ms) ship first. Full list with endpoints, tiers and runtimes: **[docs/catalog](docs/catalog/README.md)**. Interactive explorer: open [`docs/catalog/explorer.html`](docs/catalog/explorer.html) in a browser.

## Pricing

One currency (**credits**) and three plans. Every plan includes **benefits you pick** and **gacha pulls** each month.

<table>
<tr>
<th></th><th>LITE</th><th>PRO ⭐</th><th>MAX</th>
</tr>
<tr><td>Price / month</td><td><b>$29</b></td><td><b>$149</b></td><td><b>$599</b></td></tr>
<tr><td>Credits / month</td><td>3 M</td><td>20 M</td><td>100 M</td></tr>
<tr><td>Benefits you choose</td><td>1</td><td>3</td><td>5</td></tr>
<tr><td>Gacha pulls / month</td><td>1</td><td>3</td><td>10</td></tr>
<tr><td>Guaranteed drop</td><td>—</td><td>≥ 1 Rare</td><td>≥ 1 Epic</td></tr>
<tr><td>Rate limit</td><td>50 rps</td><td>250 rps</td><td>1,000 rps</td></tr>
<tr><td>Async & GPU jobs</td><td>—</td><td>✓</td><td>✓ priority queue</td></tr>
</table>

Annual billing: **−20%**, **+1 benefit slot**, **×2 pulls**.

| Compute tier | Credits / call | Examples |
|---|---|---|
| ⚡ Instant | 1 | decode, convert, verify, quote |
| 🔸 Light | 5 | PnL card, Solana tx optimize, TON trace |
| 📄 Document | 20 | PDF invoice, statement |
| 🔶 Heavy | 50 | Merkle tree, CSV → ledger |
| 🔥 Container | 500 | zkLogin proof, program build, NFT render |
| 💎 GPU | quoted | vanity, CREATE2, ZK proving |

Gacha odds: Common 62% · Rare 28% · Epic 8% · Legendary 2%, with a legendary guaranteed by pull 50. Rewards range from bonus credits to a free Launch Pack. All numbers live in [`config/pricing/`](config/pricing).

AI agents can skip the account and **pay per call with x402**, or plug in through **MCP**.

## Architecture

```mermaid
flowchart LR
  APP[Apps & SDK] -->|API key| GW
  AGENT[AI agents] -->|MCP · x402| GW
  subgraph Cloudflare
    GW[Gateway Worker<br/>Rust] --> DO[(Account DO<br/>credits · rate limit)]
    GW --> CH[Chain Workers · Rust/WASM<br/>EVM · Solana · TON · Sui · BTC · util]
    GW --> Q[[Queues · Workflows]]
    Q --> CT[Containers<br/>Rust + toolchains]
    Q --> BR[Browser Run]
    Q --> R2[(R2)]
    WEB[Next.js<br/>dashboard · docs · pricing] --> GW
  end
  CH --> RPC[(RPC providers)]
  Q --> GPU[External GPU]
```

- **Rust everywhere on the backend**: `workers-rs` Workers compiled to WASM, one per chain, behind a gateway that owns auth, credits and rate limits.
- **Next.js** frontend on Cloudflare (OpenNext): dashboard, docs, pricing, gacha.
- **TypeScript** for the SDK and all tooling.
- Heavy work goes async: Queues and Workflows, Containers for native toolchains, Browser Run for PDFs, an external pool for GPU.

Details: [SRS](docs/srs/SRS.md) · [ADR-0002](docs/decisions/0002-cloudflare-primary-platform.md) · [ADR-0005](docs/decisions/0005-stack-rust-backend-nextjs-frontend.md) · [ADR-0009](docs/decisions/0009-monorepo-layout-chain-modules.md)

## Principles

- **Functions, not datasets.** No labels, no detection scores. ([ADR-0001](docs/decisions/0001-functional-apis-only.md))
- **Never your keys.** Unsigned transactions out, split-key vanity, nothing secret in. ([ADR-0006](docs/decisions/0006-non-custodial-no-private-keys.md))
- **Exact to the last unit.** Golden vectors for every API; quotes match on-chain to the wei and lamport.
- **Pay only for success.** Failed calls and jobs cost nothing.

## Roadmap

- [x] Product design: 99-API catalog, pricing, plans, benefits, gacha
- [x] SRS, ADRs, memory and agent playbooks
- [ ] **Phase 0** — monorepo, gateway Worker, auth, credits ledger, Next.js shell
- [ ] **Phase 1** — 16 MVP APIs, billing (Polar + stablecoins), benefits, gacha, TS SDK
- [ ] **Phase 2** — async jobs, webhooks, PDFs, containers
- [ ] **Phase 3** — MCP server and x402
- [ ] **Phase 4** — GPU jobs and ZK (vanity, CREATE2/3, zkLogin, proving)
- [ ] **Phase 5** — the rest of the catalog

## Repository

```
├── AGENTS.md              how agents (and humans) work here
├── CLAUDE.md              Claude Code entry point (imports AGENTS.md)
├── config/pricing/        plans · credit tiers · benefits · gacha (source of truth)
├── docs/
│   ├── srs/SRS.md         requirements (FR-*, NFR-*)
│   ├── decisions/         ADRs 0001–0011
│   └── catalog/           apis.json · generated table · explorer.html
├── memory/                project memory for agents
├── scripts/               TypeScript tooling
└── .claude/skills/        playbooks: add-api, add-chain, catalog-update, pricing-config, write-adr, update-memory
```

Application code (`apps/`, `workers/`, `crates/`, `containers/`, `packages/`) arrives with Phase 0.

```bash
pnpm catalog:build   # regenerate the catalog table from apis.json
pnpm catalog:check   # fail if it is stale
pnpm config:check    # validate pricing config
```

## Contributing

Start with [AGENTS.md](AGENTS.md). Every API begins as an entry in [`apis.json`](docs/catalog/apis.json) and ships with golden test vectors. Decisions go in [`docs/decisions/`](docs/decisions/README.md).

## License

TBD.

<div align="center">
<sub>Built by Gumpbox</sub>
</div>
