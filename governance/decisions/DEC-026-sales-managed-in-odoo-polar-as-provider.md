# DEC-026 · Sales are managed in Odoo; Polar is an external payment provider

- Status: Decided
- Decided: 2026-12-05 by Founder ("Anh muốn quản lý qua ERP, Polar sẽ được quản lý như một external module. Nên ERP phải manage luôn phần bán hàng").
- **Decision:** the sales process lives in Odoo: products, pricelists, quotations, sales orders, invoices and payment links. Polar (the merchant of record, [ADR-011](../adrs/ADR-011-payments-polar-and-stablecoins.md)) is an external payment provider behind the billing Worker. Odoo never talks to Polar directly. Details: [ADR-024](../adrs/ADR-024-sales-in-odoo-prices-stay-in-config.md).
- Decided by: Founder
- Depends on: DEC-024, DEC-025
- Supersedes: nothing. It widens what DEC-024 gave Odoo (it was leads and orders, now the whole sales process).
