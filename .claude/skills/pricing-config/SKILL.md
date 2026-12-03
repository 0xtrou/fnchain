---
name: pricing-config
description: Change plans, credit tiers, benefits or gacha odds and rewards in config/pricing, and implement their effects. Use for any pricing, plan, benefit or gacha change.
---

# Change pricing, benefits or gacha

All commercial numbers live in `config/pricing/` ([ADR-0004](../../../docs/decisions/0004-three-plans-benefits-gacha.md), [ADR-0010](../../../docs/decisions/0010-catalog-and-config-as-source-of-truth.md)).

| File | Holds |
|---|---|
| `credit-tiers.json` | credits per call per tier, billing rules |
| `plans.json` | exactly three plans LITE/PRO/MAX, annual modifiers |
| `benefits.json` | pickable benefits, list value, `min_plan` |
| `gacha.json` | rarities and weights (sum 100), rewards with typed effects, pity |

## Rules
- Exactly three plans. Adding a fourth needs a new ADR approved by the owner.
- Gacha weights must sum to 100; every rarity needs at least one reward.
- Reward `effect.type` must be one the server implements: `credits_pct`, `credits_flat`, `benefit_trial`, `benefit_slot`, `free_calls`, `free_jobs`, `discount_next_invoice`, `bundle`, `plan_upgrade`. A new type needs server code + tests first.
- Rolls happen on the server with a CSPRNG; the UI only displays results and odds from the same config.
- Do not add rules, disclaimers or legal panels to the gacha UI unless the owner asks ([owner preferences](../../../memory/owner-preferences.md)).

## Steps
1. Edit the JSON.
2. `pnpm config:check`.
3. If you changed a tier's credits, run `pnpm catalog:build` (the catalog shows credits).
4. Gacha changes: run the distribution test (1,000,000 simulated pulls within ±0.2 pp of weights; pity and monthly guarantee hold).
5. Note the change and reason in `memory/learnings.md` if it came from measured costs.
