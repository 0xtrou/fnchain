# admin

The internal ERP and CRM, for the team. Odoo Community 19 with one custom addon, `gumpbox_admin` ([ADR-023](../../governance/adrs/ADR-023-admin-on-odoo.md), [DEC-024](../../governance/decisions/DEC-024-admin-on-odoo.md)).

## Owns
- A mirror of platform accounts and orders (read-only copies keyed by the platform id).
- A lead pipeline that follows the product funnel: New signup, Key created, First API call, Paid, Cancelled. It uses Odoo's CRM, so the team gets the kanban pipeline, activities, contacts and email marketing without custom screens.
- The webhook endpoint (`/gumpbox/webhook`) and a 15-minute backfill cron. Contract: [console-api.md section 7](../../governance/product/design/console-api.md).
- Nothing on Cloudflare. Odoo never writes to D1 and never holds a user session.

## Layout
```
docker-compose.yml        Odoo 19 and Postgres 16 for the VPS
.env.example              ODOO_DB_PASSWORD, ODOO_MASTER_PASSWORD (copy to .env, never commit)
addons/gumpbox_admin/
  models/                 gumpbox.account, gumpbox.order, gumpbox.event
  controllers/webhook.py  signed webhook receiver
  data/                   pipeline stages, UTM source, cron, system parameters
  views/ security/        list and form views, menu, access rules
```

## Run on the VPS
```bash
cd packages/admin
cp .env.example .env            # set both passwords
docker compose --env-file .env up -d
```
Open `http://127.0.0.1:8069` through Cloudflare Access, create the database, then install **Gumpbox Admin** from Apps. In Settings, Technical, System Parameters set:

| Key | Value |
|---|---|
| `gumpbox.webhook_secret` | the shared secret the platform signs events with |
| `gumpbox.admin_api_base` | the Worker origin that serves `/v1/admin/*` |
| `gumpbox.admin_token` | the service token (`GBX_ADMIN_TOKEN` on the Workers) |

## Check
```bash
bun run --filter @gumpbox-api/admin check    # compiles the Python and parses every XML file
```

## Status
Written without a running Odoo (the authoring sandbox has no Docker daemon). It compiles and the XML is well formed, but it has not been installed. Install it on a test database first and fix what Odoo reports. The platform side (admin endpoints, webhook sender) belongs to the backend work and does not exist yet.

## Scope
Customers, leads, orders and money only. No HR modules and no physical-goods modules ([DEC-025](../../governance/decisions/DEC-025-odoo-scope-no-hr-agentic-workflow.md)). The team is agentic workflows, so agents operate Odoo through its external API and automated actions.

## Not here yet
Accounting and invoices. The merchant of record (Polar) invoices customers, so Odoo records orders and revenue first. Journal entries come when the founder asks for them.
