# MEM-022 · Stored credit amounts are millicredits; old credits need no migration

- Date: 2026-12-05.
- Source: the credit redenomination (DEC-042, ADR-029), read against `packages/billing`, `packages/gateway`, `packages/usage` and `packages/identity`.
- Related: ADR-029, ADR-003 (superseded), `packages/shared/core/src/credits.rs`, `packages/web/lib/credits.ts`.

- **One ADR-003 credit is exactly one millicredit.** ADR-003 priced a credit at USD 0.00001; ADR-029 prices a millicredit (a thousandth of a USD 0.01 credit) at the same USD 0.00001. Every integer the platform had stored (AccountDO wallet and cap, D1 ledger, orders, invoices, `usage_minute`, `usage_call`, raw events in R2, signed pay-link claims, Polar checkout metadata) keeps its value and is now read as millicredits. No migration was written or needed.
- **Formulas that divided by 1,000,000 did not change.** "Cents per million old credits" equals "cents per 1,000 credits" equals "cents per million millicredits", so the top-up quote and the overage invoice are the same arithmetic with renamed fields (`usd_cents_per_thousand_credits`, `overage_usd_per_thousand_credits`).
- **Only edges convert.** Worker-to-worker JSON keeps integer millicredits under the old field names (`list_credits`, `credits`, `remaining`, `daily_limit_credits`), so Workers can deploy in any order. Public JSON, `X-Credits-*` headers, error bodies (`credits_required`, `credits_remaining`, `cap_credits`, `daily_limit_credits`) and MCP `_meta` carry credit strings. The Odoo admin gets whole credits because its fields are integers.
- **Config units:** whole credits as JSON integers (`credits_month`, top-up limits, `credits_flat`), per-call prices as credit strings (`"0.005"`). `Credits` deserializes both; a JSON float such as `0.5` is rejected on purpose.
- **Not automatic after deploy:** the Odoo parameter `snapfzz.plan_credits` (seeded `noupdate`) must be edited by hand, and `scripts/polar-setup.ts` must run once so Polar product descriptions show the new credit numbers (prices are unchanged).
