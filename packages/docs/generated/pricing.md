# Pricing reference

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

From `packages/pricing/*.json` (version `f59ea532199a`). One credit is USD 0.01 at list price; amounts show up to three decimals (`0.001` credit).

## Plans

| | LITE | PRO | MAX |
|---|---|---|---|
| Price / month | $29 | $149 | $599 |
| Credits / month | 3,000 | 20,000 | 100,000 |
| Overage / 1,000 credits | $12 | $9 | $7 |
| Benefit slots | 1 | 3 | 5 |
| Draws / month | 1 | 3 | 10 |
| Monthly guarantee | none | rare | epic |
| Rate limit | 50 rps | 250 rps | 1000 rps |
| Tiers | instant, light, document | instant, light, document, heavy, container, gpu | instant, light, document, heavy, container, gpu |

Yearly: 20% off, +1 benefit slot, ×2 draws. Test keys: 100 credits a month, 10 rps, tiers instant, light, document.

## Credits per call

| Tier | Credits |
|---|---|
| Instant | 0.001 |
| Light | 0.005 |
| Document | 0.02 |
| Heavy | 0.05 |
| Container | 0.5 |
| GPU | quoted |

## Benefits

| Benefit | Min plan | Available |
|---|---|---|
| Unlimited PnL cards | lite | yes |
| Wallet ×2 | lite | yes |
| TON payouts 10k | lite | not yet |
| 2,000 zkLogin proofs | lite | yes |
| Tax report | lite | yes |
| Vanity address | lite | yes |
| Rate limit ×2 | lite | yes |
| Keep unused credits 3 months | lite | yes |
| No agent markup | lite | not yet |
| 30-day logs and retries | lite | not yet |
| Merkle distribution | pro | yes |
| Priority queue | pro | not yet |
| White-label cards | pro | not yet |
| Dedicated engineer | max | not yet |
| 99.99% SLA | max | not yet |

## Draw odds

| Rarity | Weight |
|---|---|
| Common | 62% |
| Rare | 28% |
| Epic | 8% |
| Legendary | 2% |

A legendary is guaranteed after 50 draws without one.
