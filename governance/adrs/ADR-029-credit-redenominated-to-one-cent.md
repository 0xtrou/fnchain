# ADR-029 · One credit is USD 0.01; the code counts millicredits

- Status: Accepted
- Date: 2026-12-05
- Supersedes: [ADR-003](ADR-003-credit-unit-and-compute-tiers.md)
- Decided by: founder ([DEC-042](../decisions/DEC-042-credit-is-one-cent.md))

## Context
ADR-003 set one credit at about USD 0.00001 so that the cheapest call cost a whole credit. Every number a customer saw was large: LITE gave 3,000,000 credits a month, a top-up was priced per million credits, a balance read `11,204,310`. The founder asked for numbers 1000× smaller.

A credit worth USD 0.01 makes per-call prices fractions of a credit. The rules still forbid floats for money (CLAUDE.md §3.6), so the code needs an integer unit below the credit.

## Decision
1. **One credit is USD 0.01 at list price.** Every customer-visible credit number is 1000× smaller. The economics do not change: each plan buys the same calls for the same price.

   | | Before (ADR-003) | Now |
   |---|---|---|
   | LITE / PRO / MAX a month | 3,000,000 / 20,000,000 / 100,000,000 | 3,000 / 20,000 / 100,000 |
   | Test keys a month | 100,000 | 100 |
   | Top-up price | $12 per 1,000,000 credits | $12 per 1,000 credits |
   | Top-up min / step / suggested / max | 1M / 100k / 5M / 500M | 1,000 / 100 / 5,000 / 500,000 |
   | Overage (LITE / PRO / MAX) | $12 / $9 / $7 per 1M credits | $12 / $9 / $7 per 1,000 credits |
   | Gacha `credits_flat` | 100,000 and 10,000,000 | 100 and 10,000 |

2. **Credits per call, by tier.** Values live in `packages/pricing/credit-tiers.json`; each API's tier lives in `packages/catalog/apis.json`.

   | Tier | Typical work | Credits / call |
   |---|---|---|
   | `instant` | < 5 ms CPU: decode, convert, verify, quote | 0.001 |
   | `light` | 5–100 ms: image cards, Solana tx optimize, TON trace | 0.005 |
   | `document` | Browser Run HTML → PDF/PNG | 0.02 |
   | `heavy` | 0.1–5 s or large files on Queues/R2 | 0.05 |
   | `container` | seconds–minutes in a container | 0.5 |
   | `gpu` | external GPU | quoted per job |

3. **The integer unit is the millicredit (mc): 1 credit = 1000 mc.** Every stored and computed amount is an integer count of millicredits: the AccountDO wallet, lots, reservations, cap and daily limits; the D1 ledger, orders, invoices and usage tables; raw events; worker-to-worker JSON; signed pay-link claims and Polar checkout metadata. One millicredit equals one ADR-003 credit, so **existing stored balances and records are already in millicredits and need no migration**.
4. **Customers see credits.** At the edges (console API, usage API, `X-Credits-Used` / `X-Credits-Remaining`, error bodies, MCP `_meta` and catalog data, generated docs, the web app) a credit amount is a decimal string with at most three decimals, trailing zeros dropped: `"0.001"`, `"2999.995"`, `"3000"`. Inputs take a whole number of credits or such a string. `snapfzz_shared_core::credits::Credits` is the only conversion in Rust; `packages/web/lib/credits.ts` in the web app. The Odoo admin receives whole credits (rounded down), because its fields are integers.
5. **Config is written in credits.** Whole amounts (`credits_month`, top-up limits, `credits_flat`) are JSON integers of credits; per-call prices (`credit-tiers.json` `credits`, catalog `credits_per_call`) are credit strings. `credit_reference_usd_cents: 1` replaces `credit_reference_usd: 1e-05`. Prices per 1,000 credits are `overage_usd_per_thousand_credits` and `usd_cents_per_thousand_credits`.
6. Unchanged from ADR-003: charge only on success (2xx); a failed call costs nothing, whatever the cause; refund failed jobs; return `X-Credits-Used` and `X-Credits-Remaining` on every metered response.

## Consequences
- No data migration. Production D1 rows, AccountDO state, raw events and outstanding pay links keep their numbers and are read as millicredits.
- The console and usage APIs change shape: credit amounts become strings, and `overage_usd_cents_per_million_credits` / `usd_cents_per_million_credits` become `…_per_thousand_credits`. The web app is deployed together with the Workers. Clients that parsed `X-Credits-*` as integers must accept decimals.
- Polar product and discount amounts are USD and do not change (min, max and preset top-up amounts are the same cents). Product descriptions name credit amounts, so `scripts/polar-setup.ts` now updates a product whose description changed; run it once after deploy.
- The Odoo system parameter `snapfzz.plan_credits` is seeded `noupdate`; an existing database must be edited by hand to `{"lite": 3000, "pro": 20000, "max": 100000}`.
- Benefit multipliers and the gacha percentage rewards act on millicredits, so their rounding is exactly what it was.
- Instant-tier gross margin and the container tier's profitability are as in ADR-003. Real costs per API are still measured in beta (NFR-OBS-3) and tiers adjusted through config.
