# MEM-025 · Odoo cannot call signed internal endpoints; it uses admin-token routes

- Date: 2026-12-05.
- Source: reading `packages/shared/edge`, `packages/billing/workers/billing/src/admin.rs`, `packages/admin/addons/snapfzz_admin/models/snapfzz_account.py` and `packages/gateway/workers/gateway/src/lib.rs` while building feedback tickets (ADR-032).
- Related: ADR-023, ADR-032, MEM-015.

- **Internal endpoints are Worker-to-Worker only.** `/internal/*` routes check a signed header made with `INTERNAL_SECRET` and are reached through service bindings. Odoo runs on a VPS, holds neither, and cannot reach a Worker that has no public hostname.
- **What Odoo uses instead:** `https://<origin>/v1/admin/*` with `Authorization: Bearer <SNAPFZZ_ADMIN_TOKEN>`, set in Odoo as `snapfzz.admin_token`. Billing serves its admin routes on its own origin (`snapfzz.admin_api_base`). The feedback Worker has no public hostname, so the gateway forwards `/v1/admin/feedback/*` to it and Odoo reads that origin from `snapfzz.feedback_api_base` (the API origin).
- **A new domain that Odoo must call needs three things:** the route under `/v1/admin/`, the `SNAPFZZ_ADMIN_TOKEN` secret in that Worker's `deploy/production.json` entry, and a gateway forward if the Worker is not public.
- **Odoo mirrors, it does not proxy.** A list that agents and staff filter and group needs real records; Odoo has no virtual list model. Mirror by `updated_since` on a cron, and make every action call the platform first and then overwrite the local copy with the answer.
- **Dev dependency:** the local dev stack (`scripts/dev.ts`) already writes `SNAPFZZ_ADMIN_TOKEN` into every Worker's `.dev.vars`.
