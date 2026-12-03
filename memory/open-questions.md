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

## Resolved
- Stack → ADR-0005. Plans → ADR-0004. Payments direction → ADR-0011 (pending Q-1).
