# snapfzz_sales_ux

Lightning-style sales screens on Odoo CRM and Sales (Odoo 19 Community). It changes views only; the one Python file adds computed fields on `crm.lead`. It depends on `snapfzz_admin`, `crm` and `sale_management`.

## Screens

- **Opportunity form**
  - Path bar: the stage statusbar is clickable. Mark as won and Mark as lost sit in the header next to it.
  - Highlights panel: account email, plan, status, credits left, revenue and days in stage, read from the linked `snapfzz.account`.
  - Tabs: Details, Orders (the account's orders), Usage (active keys, last API call), Notes. Chatter shows on the right on wide screens.
- **Pipeline (kanban)**: each card shows plan badge, revenue, source and days in stage. Column headers show the sum of expected revenue.
- **All leads (list)**: optional columns for plan, status, revenue, source and days in stage. Filters: My leads, Stuck in stage over 3 days, Paid, Cancelled. Group by source or plan. Search by account email, plan and source.
- **Sales home**: graph, pivot and list of leads by stage. **Leads by source** and **Won revenue by month** are separate menu items in the same style. All three sit at the top of the Snapfzz menu.
- **Quotation form**: highlights row with customer, account, total and payment link. The order states show in the path bar. Create payment link stays in the header.

## Fields added on `crm.lead`

`snapfzz_account_id` (computed from `snapfzz.account.lead_id`, searchable), related `snapfzz_email`, `snapfzz_plan`, `snapfzz_status`, `snapfzz_credits_left`, `snapfzz_revenue`, `snapfzz_active_keys`, `snapfzz_last_call_at`, `snapfzz_order_ids`, and computed `days_in_stage` (not stored, so it cannot be filtered on; the Stuck filter uses `date_last_stage_update`).

## Notes

- No new models, so no access rules.
- Paid is matched by `stage_id.is_won`; Cancelled is matched by stage name.
