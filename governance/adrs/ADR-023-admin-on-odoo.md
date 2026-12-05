# ADR-023 · Admin on Odoo Community with a Gumpbox addon

- Status: Accepted
- Date: 2026-12-05
- Exception to: [ADR-005](ADR-005-stack-rust-backend-nextjs-frontend.md) (stack). Python is allowed in `packages/admin` and nowhere else.

## Context
The founder wants an internal admin in ERP style, with a Salesforce-like UX to manage marketing and leads ([DEC-024](../decisions/DEC-024-admin-on-odoo.md)). Building that in Next.js would mean writing a CRM pipeline, email marketing, contacts and accounting from nothing. Odoo Community (LGPL-3) already has all of them. The founder also named Odoo as the way to move fast.

The platform data is on Cloudflare: user and transactional data in D1 ([ADR-016](ADR-016-data-placement-d1-records-r2-chain-data.md)). Odoo runs on Python and Postgres, so it runs on the VPS the founder has (4 cores, 8 GB), not on Workers.

## Decision
1. **Odoo 19 Community** in `packages/admin`, run with Docker Compose (Odoo and Postgres 16) on the VPS, behind Cloudflare Access. Standard Odoo apps used: CRM, Email Marketing, Contacts. Accounting comes when invoicing is needed.
2. **One custom addon**, `gumpbox_admin`, in `packages/admin/addons/`. It owns:
   - mirrors of platform accounts and orders (read-only copies, keyed by the platform id);
   - a lead pipeline that follows the product funnel: New signup, Key created, First API call, Paid, Cancelled;
   - a signed webhook endpoint and a cron that backfills from the Admin API.
3. **Odoo never writes to D1 or calls a Worker with a user session.** The platform pushes events to Odoo (signed webhook) and Odoo reads through the Admin API with a service token. Both are in [console-api.md §8](../product/design/console-api.md). A domain writes only its own stores (ADR-019): Odoo keeps its own Postgres.
4. **Upstream Odoo is not vendored.** The repo holds only our addon and the compose file. The Odoo image comes from the official `odoo` image on Docker Hub.
5. **No secrets in the repo.** The webhook secret, the admin token and the Odoo master password are set on the VPS (`.env`, Odoo system parameters).

## Consequences
- Python appears in the repo, in one package. CLAUDE.md rule 1 notes the exception.
- Admin endpoints and webhooks must exist on the identity and billing Workers. The backend session owns them.
- Odoo upgrades about once a year. The addon pins the Odoo series (`19.0`).
- The addon was written without a running Odoo in the authoring sandbox (no Docker daemon). It compiles and its XML parses. It must be installed and tried on the VPS before anyone relies on it.
- Invoices stay with the merchant of record (Polar) at first. Odoo records orders and revenue; journal entries come later.
