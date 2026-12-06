# snapfzz_revenue

Subscription revenue metrics for Odoo Community 19, which has no Subscriptions app. It reads the account mirror from `snapfzz_admin` and keeps one `snapfzz.revenue.snapshot` row per day. Menu: Snapfzz, Revenue.

Money is stored as integer USD cents. The Float fields (`mrr`, `arr`, and so on) are display copies for graphs and pivots. Prices are not in this addon: they are read from the Odoo products `snapfzz_admin.product_<plan>_<month|year>`, which are generated from `packages/pricing` ([ADR-024](../../../../governance/adrs/ADR-024-sales-in-odoo-prices-stay-in-config.md)).

## Definitions

| Metric | How it is computed |
|---|---|
| MRR per account | Monthly plan: the monthly product price. Yearly plan: the yearly product price (full year) divided by 12, rounded half up to the cent. Status `canceled` or plan `none`: 0. |
| Paying account | An account with MRR above 0. `past_due` accounts still pay, so they count, and they are also reported in `past_due_subscribers`. |
| MRR | Sum of MRR over all paying accounts. |
| ARR | MRR times 12. |
| `mrr_lite`, `mrr_pro`, `mrr_max` | MRR split by plan (plan mix). |
| New subscribers | Paying today, not paying in the previous snapshot. |
| Churned subscribers | Paying in the previous snapshot, not paying today. |
| Churned MRR | Their MRR as it was in the previous snapshot. |
| Net new MRR | MRR today minus MRR in the previous snapshot. It includes upgrades and downgrades, not only new and churned accounts. |
| Top-ups | Sum of `snapfzz.order` with kind `topup`, status `paid` and `ordered_at` on that day (UTC). |
| x402 revenue and calls | Sum of `snapfzz.x402.settlement` amount and calls with `day` equal to that day. |

The previous snapshot is the latest one with an earlier date. The exact set of paying accounts is stored on each snapshot (`account_ids`, plus `account_mrr_json` for their MRR), so the new and churned counts are exact set differences. The first snapshot has no baseline, so its new, churned and net new values are 0.

MRR and subscribers are stocks. In pivots, read them per day; do not add them across days.

## Computation

- `snapfzz.revenue.snapshot._compute_for_day(date)` computes and upserts the row for that date. Running it again gives the same row (the date is unique).
- Cron `Snapfzz: compute today's revenue snapshot` runs it once a day.
- `action_backfill(days)` (list view, Action menu, "Backfill the last 30 days") computes the last N days, oldest first. The mirror keeps only the current plan, billing and status, so a past day uses today's values for the accounts that had signed up by then. Backfilled MRR is an estimate, backfilled churn is 0, and top-ups and x402 are exact.

## Screens

- Dashboard: MRR line graph, pivot by plan, snapshot list.
- Net new MRR: bar graph by day.
- Churn: accounts with status `canceled` and last change in the last 30 days. The mirror has no cancel date, so "last change" (`write_date`) stands in for it.
- x402 revenue: graph by day, pivot by chain and asset.
- Accounts list: optional columns `mrr`, `lifetime_value` (paid orders in USD) and `months_active` (whole months since signup).

## Tests

`tests/test_mrr_lib.py` covers the pure arithmetic in `lib/mrr.py` and runs without Odoo: `python3 tests/test_mrr_lib.py` from this directory. `tests/test_snapshot.py` needs Odoo (`--test-tags /snapfzz_revenue`).
