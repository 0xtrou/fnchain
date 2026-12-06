# ADR-024 · Sales in Odoo, price definitions stay in `packages/pricing`

- Status: Accepted
- Date: 2026-12-05
- Relates to: [ADR-010](ADR-010-catalog-and-config-as-source-of-truth.md), [ADR-011](ADR-011-payments-polar-and-stablecoins.md), [ADR-023](ADR-023-admin-on-odoo.md)

## Context
The founder wants sales managed in the ERP, with Polar treated as an external module ([DEC-026](../decisions/DEC-026-sales-managed-in-odoo-polar-as-provider.md)). But the gateway and the billing Worker read plans, credits and promotions from `packages/pricing`. If prices were edited in Odoo, the two would drift, and a customer could be charged one price and given another plan.

## Decision
1. **Price definitions stay in `packages/pricing`.** A generator (`packages/admin/scripts/export-products.ts`) writes Odoo products and a pricelist from `plans.json`, `promotions.json` and the annual discount: one product per plan and billing period, and one pricelist per promotion with its dates and percentages. The files are checked in and a check fails when they are stale. In Odoo these records are read-only by convention. To change a price, change the config.
2. **Odoo owns the sales process:** customers, quotations, sales orders, invoices, and the link to pay.
3. **Polar stays behind the billing Worker.** Money moves like this:
   - self-serve: the web app and the billing Worker create the Polar checkout; Polar's webhook reaches the billing Worker, which activates the plan and sends `order.paid` to Odoo;
   - sales-assisted: a person or an agent confirms a quotation in Odoo and presses "Create payment link". Odoo calls the billing Worker admin API; the Worker creates the Polar checkout and returns a `pay_url`; payment then follows the self-serve path.
4. **On `order.paid`, Odoo creates a confirmed sales order and an invoice** for the order, so revenue and invoices live in the ERP. The invoice is an internal record; Polar remains the legal seller to the customer while it is the merchant of record.
5. **x402 is included.** Agents that pay per call have no account. The platform aggregates their calls per payer wallet and day and sends one `x402.settled` event. Odoo keeps a settlement record, a partner keyed by the wallet, a sales order and an invoice, so pay-per-call revenue sits next to plan revenue.
6. **Subscriptions and MRR:** Odoo Community has no Subscriptions app. MRR comes from the account mirror (`plan`, `billing`, `status`), not from Odoo recurring invoices.

## Consequences
- The billing Worker needs one more admin endpoint (`POST /v1/admin/payment-links`, [console-api.md section 7](../product/design/console-api.md)). The backend session owns it.
- The addon now depends on Odoo's Sales and Accounting (invoicing) apps.
- Promotions with a duration in months (the monthly offer of the year-end sale) cannot be fully expressed in an Odoo pricelist. The pricelist carries the percentage and the dates; the duration is enforced by the platform.
- Anything that needs full accounting reports or bank reconciliation is still Enterprise-only, or an OCA module.
- Written and compiled without a running Odoo. Install on a test database before relying on it.
