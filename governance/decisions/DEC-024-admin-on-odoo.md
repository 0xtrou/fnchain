# DEC-024 · Admin runs on Odoo, with ERP and a Salesforce-style CRM for leads and marketing

- Status: Decided
- Decided: 2026-12-05 by Founder ("Admin phải là ERP style", "dùng odoo luôn cho lẹ", "kiếm source erp rồi custom", "Cần có Salesforce UX để quản lý marketing và leads", "Đúng vậy dùng odoo đi").
- **Decision:** the internal admin is Odoo Community, customised with a Gumpbox addon, not a hand-built Next.js app. It covers the ERP side (accounts, orders, later accounting and invoices) and the CRM side (leads, pipeline, email marketing). Details: [ADR-023](../adrs/ADR-023-admin-on-odoo.md).
- Decided by: Founder
- Depends on: DEC-019
- Supersedes: nothing. It is an exception to the stack rule in [ADR-005](../adrs/ADR-005-stack-rust-backend-nextjs-frontend.md): Python is allowed in `packages/admin` only.
