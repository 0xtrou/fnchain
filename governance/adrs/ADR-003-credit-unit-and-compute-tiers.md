# ADR-003 · One credit unit, priced by compute tier

- Status: Superseded by ADR-029
- Date: 2026-12-03

## Context
99 APIs with very different costs need one simple price that customers can predict.

## Decision
A single unit, the **credit** (about USD 0.00001 at list price). Each API belongs to one tier:

| Tier | Typical work | Credits / call |
|---|---|---|
| `instant` | < 5 ms CPU: decode, convert, verify, quote | 1 |
| `light` | 5–100 ms: image cards, Solana tx optimize, TON trace | 5 |
| `document` | Browser Run HTML → PDF/PNG | 20 |
| `heavy` | 0.1–5 s or large files on Queues/R2 | 50 |
| `container` | seconds–minutes in a container | 500 |
| `gpu` | external GPU | quoted per job |

Values live in `packages/pricing/credit-tiers.json`; each API's tier lives in `packages/catalog/apis.json`.

Rules: charge only on success (2xx); a failed call costs nothing, whatever the cause; refund failed jobs; return `X-Credits-Used` and `X-Credits-Remaining` on every metered response.

## Consequences
- Instant-tier gross margin is above 90% on Workers; container tier stays profitable at 500 credits for typical job lengths.
- Real costs per API must be measured in beta (cost dashboard, NFR-OBS-3) and tiers adjusted through config, not code.
