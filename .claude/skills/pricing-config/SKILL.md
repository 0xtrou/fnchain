---
name: pricing-config
description: Change plans, credit tiers, benefits, gacha odds and rewards, or promotions in packages/pricing, and implement their effects. Use for any pricing, plan, benefit or gacha change.
---

# Change pricing, benefits or gacha

Billing is **off by default** on a self-hosted Fnchain ([ADR-054](../../../governance/adrs/ADR-054-self-hosted-deploy-config-and-billing-off.md), DEC-079): these numbers take effect only on a deployment whose deploy config sets `billing.enabled` to true. Keep them valid anyway (`bun run config:check` is in the gate), and gate any new commercial entry point on `BILLING_ENABLED` (Workers: `billing_enabled(env)`; web: `BILLING_ENABLED` in `packages/web/lib/site.ts`).

All commercial numbers live in `packages/pricing/` ([ADR-004](../../../governance/adrs/ADR-004-three-plans-benefits-gacha.md), [ADR-010](../../../governance/adrs/ADR-010-catalog-and-config-as-source-of-truth.md)).

| File | Holds |
|---|---|
| `credit-tiers.json` | credits per call per tier (credit strings such as `"0.005"`), `credit_reference_usd_cents`, billing rules |
| `plans.json` | exactly three plans LITE/PRO/MAX, annual modifiers |
| `benefits.json` | pickable benefits, list value, `min_plan` |
| `gacha.json` | rarities and weights (sum 100), rewards with typed effects, pity |
| `promotions.json` | dated sales: plans, offers per billing period, percent, duration |
| `jackpot.json` | the free public jackpot (DEC-070): `id`, start and end, two pots (`web` human, `cli` agent) in whole credits, prizes with weights (sum 100) and a gacha rarity, `daily_spins`, `cooldown_minutes`, `credit_expiry_hours`, `ip_daily_spins`, `recent_wins` |

## Rules
- **Units ([ADR-029](../../../governance/adrs/ADR-029-credit-redenominated-to-one-cent.md)).** One credit is USD 0.01. Config is written in credits: whole amounts (`credits_month`, top-up `min/max/step/suggested_credits`, `credits_flat`) are JSON integers; per-call prices are strings with at most three decimals (`"0.001"`). Never a JSON float for credits. Prices per credits are `…_per_thousand_credits`. The code converts to integer millicredits (1 credit = 1000 mc) with `fnchain_shared_core::credits::Credits` (Rust) or `packages/web/lib/credits.ts`; never multiply or divide by 1000 by hand elsewhere, and never format a millicredit count for a customer without converting it.
- A top-up step must cost a whole number of cents (`step_credits × usd_cents_per_thousand_credits` divisible by 1,000); `config:check` enforces it.
- Exactly three plans. Adding a fourth needs a new ADR approved by the owner.
- Gacha weights must sum to 100; every rarity needs at least one reward.
- Reward `effect.type` must be one the server implements: `credits_pct` (also the "+N% credits this month" rewards), `credits_flat`, `benefit_trial`, `benefit_slot`, `free_calls`, `free_jobs`, `discount_next_invoice`, `bundle`, `plan_upgrade`. A new type needs server code + tests first.
- Benefit effect `monthly_credits_bonus { percent }` adds that percent to every monthly credit grant (`billing/core/src/period.rs`, `credits_bonus_percent`); effects add up.
- Plan changes ([ADR-049](../../../governance/adrs/ADR-049-plan-changes-upgrade-now-downgrade-next-cycle.md)): a subscriber changes plan with Polar's subscription update, never a second checkout. An upgrade's prorated charge is checked against the period prices from `plans.json` (`fnchain_billing_core::plan_change::period_price_cents`: monthly list, yearly less the annual discount) within one cent per order line. After a price change run `bun scripts/polar-setup.ts` so the Polar products match, or every upgrade is held as `plan_change_amount_mismatch`. Run `cargo test -p fnchain-billing-core plan_change`.
- Rolls happen on the server with a CSPRNG; the UI only displays results and odds from the same config.
- Free jackpot ([ADR-046](../../../governance/adrs/ADR-046-free-jackpot-in-billing.md)): pot sizes, prizes and limits come only from `jackpot.json` (Rust `fnchain_billing_core::jackpot`, web `lib/config.ts`). It is not in the pricing hash. Refilling or resizing a running jackpot means a new `id` (new pots); changing pot credits under the same `id` does not change pots already created in D1. Run `bun test scripts/jackpot-sql.test.ts` and `cargo test -p fnchain-billing-core jackpot` after a change.
- Do not add rules, disclaimers or legal panels to the gacha UI unless the owner asks ([owner preferences](../../../governance/context.md)).

## Steps
1. Edit the JSON.
2. `bun run config:check`.
3. If you changed a tier's credits, set the same string as `credits_per_call` on every API of that tier in `packages/catalog/apis.json` (`catalog:check` fails otherwise), then run `bun run catalog:build` and `bun run docs:build`.
   If you changed `credits_month`, also update the Odoo parameter `fnchain.plan_credits` (`packages/admin/addons/fnchain_workflows/data/config_parameters.xml`, plus the running Odoo by hand) and run `bun run --filter @fnchain/admin products:build`.
4. Gacha changes: run the distribution test (1,000,000 simulated pulls within ±0.2 pp of weights; pity and monthly guarantee hold).
5. If it came from measured costs, record the numbers in a MEM note. A price change is a founder decision: record it as a DEC.
