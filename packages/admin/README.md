# admin

The internal ERP and CRM, for the team. Odoo Community 19 with one custom addon, `fnchain_admin` ([ADR-023](../../governance/adrs/ADR-023-admin-on-odoo.md), [DEC-024](../../governance/decisions/DEC-024-admin-on-odoo.md)).

## Owns
- A mirror of platform accounts, orders and x402 settlements (read-only copies keyed by the platform id).
- The sales process: products and pricelists generated from `packages/pricing`, sales orders and invoices created when a platform order is paid, and a "Create payment link" button on quotations ([ADR-024](../../governance/adrs/ADR-024-sales-in-odoo-prices-stay-in-config.md)).
- A lead pipeline that follows the product funnel: New signup, Key created, First API call, Paid, Cancelled.
- Feedback tickets (ADR-032): a mirror of the platform's tickets and messages, a 5-minute sync, and Reply and Close actions that call the platform first. Menu: Fnchain, Feedback tickets.
- Edge security (ADR-033): a mirror of bans and watch events, plus the guard settings (hard ban, auto watch). Adding or removing a ban, and saving the settings, call the platform first. On an event, "Ban IP" and "Ban fingerprint" create the ban, and "Same IP" lists the other events from that address. Menu: Fnchain, Security (Sales manager group).
- The webhook endpoint (`/fnchain/webhook`) and a 15-minute backfill cron. Contract: [console-api.md section 7](../../governance/product/design/console-api.md).
- Nothing on Cloudflare. Odoo never writes to D1 and never holds a user session.

## Addons
Install in this order from Apps. Each is a separate addon so one concern changes in one place.

| Addon | What it does |
|---|---|
| `fnchain_admin` | Account, order and x402 mirrors, sales documents, signed webhook, backfill cron, pipeline stages, products and pricelists |
| `fnchain_theme` | Brand colors, Geist fonts, white navbar with the Fnchain mark, centered sign-in card, browser title. Light only. Tokens are the `$fnchain-*` variables in `static/src/scss/primary_variables.scss` |
| `fnchain_sales_ux` | Salesforce Lightning-style screens on CRM and Sales: path bar, highlights row, tabbed record page, pipeline cards, list filters, Sales home. See its README |
| `fnchain_revenue` | MRR, ARR, churn, net new MRR, plan mix, top-up and x402 revenue, one snapshot a day. Odoo Community has no Subscriptions app, so this is ours. Definitions in its README |
| `fnchain_workflows` | Auditable rules the agents run (stuck signups, dunning, churn follow-up, low credits). Every seed rule starts as a dry run. Agents call it over `/jsonrpc` as a user in the `Fnchain Agent` group. `fnchain.plan_credits` mirrors `packages/pricing/plans.json` and must be updated with it |
| `fnchain_access` | Sign in to Odoo with the Cloudflare Access login (verified JWT, team keys, app audience), no second password. See its README |
| `fnchain_menu` | App switcher in titled groups (Fnchain, Customers, Finance, Workspace, System), Discuss app hidden, chat icon removed from the navbar; record chatter stays (DEC-055). See its README |
| `fnchain_secrets` | Worker secrets through the Cloudflare API: which are set or missing on each Worker, set or generate one value on every Worker that uses it, change log. Values are never stored (ADR-035). See its README |

## Layout
```
docker-compose.yml        Odoo 19 and Postgres 16 for the VPS
.env.example              ODOO_DB_PASSWORD, ODOO_MASTER_PASSWORD (copy to .env, never commit)
scripts/export-products.ts  writes data/products.xml from packages/pricing (CI checks it is current)
scripts/export-workers.ts   writes fnchain_secrets/data/workers.json from deploy/example.json (CI checks it)
addons/fnchain_admin/     mirrors, sales documents, webhook, cron, stages, products
addons/fnchain_theme/     look and feel
addons/fnchain_sales_ux/  Lightning-style CRM and quotation screens
addons/fnchain_revenue/   MRR and churn
addons/fnchain_workflows/ agent-run rules and the run log
addons/fnchain_secrets/   Worker secrets through the Cloudflare API
addons/fnchain_access/    Odoo sign-in from the Cloudflare Access login
addons/fnchain_menu/      grouped app menu, no Discuss or chat
```

## Run on the VPS
```bash
cd packages/admin
cp .env.example .env            # set both passwords
docker compose --env-file .env up -d
# create the one database, fnchain, and install every addon (about a minute)
docker compose --env-file .env run --rm -T odoo odoo -d fnchain \
  -i fnchain_admin,fnchain_theme,fnchain_sales_ux,fnchain_revenue,fnchain_workflows,fnchain_secrets,fnchain_access,fnchain_menu \
  --stop-after-init --no-http
```
The database manager is off (`list_db = False`) and Odoo serves only `fnchain`. Odoo 19 takes the master password only from its config file, so the container writes the config from `.env` at start. Change the `admin` password right after the install: it starts as `admin`.

Open `http://127.0.0.1:8069` through Cloudflare Access (or an SSH tunnel until the tunnel exists). In Settings, Technical, System Parameters set:

| Key | Value |
|---|---|
| `fnchain.webhook_secret` | the shared secret the platform signs events with |
| `fnchain.admin_api_base` | the Worker origin that serves `/v1/admin/*` |
| `fnchain.admin_token` | the service token (`FNCHAIN_ADMIN_TOKEN` on the Workers) |
| `fnchain.feedback_api_base` | the API origin (for example `https://api.YOUR_DOMAIN`), which serves `/v1/admin/feedback/*` for feedback tickets. Uses `fnchain.admin_token` too |
| `fnchain.security_api_base` | the API origin that serves `/v1/admin/security/*` (the gateway forwards it to the security Worker). Empty means `fnchain.feedback_api_base` is used. Uses `fnchain.admin_token` too |

To add feedback tickets to a running Odoo, apply `packages/feedback/migrations/0302_tickets.sql`, deploy the gateway and feedback Workers (the feedback Worker needs the `FNCHAIN_ADMIN_TOKEN` secret), then upgrade the addon: `odoo -d <db> -u fnchain_admin --stop-after-init`. Set `fnchain.feedback_api_base`; the cron `Fnchain: sync feedback tickets` fills the list. Replying needs the Sales manager group. The Odoo tests for tickets have not been written or run yet.

To add edge security to a running Odoo:
1. Apply `packages/security/migrations/0600_security.sql`.
2. Deploy `fnchain-security-security`, which needs `FNCHAIN_ADMIN_TOKEN`, then deploy the gateway.
3. Upgrade the addon: `odoo -d <db> -u fnchain_admin --stop-after-init`.
4. Set `fnchain.security_api_base`, or leave it empty to use `fnchain.feedback_api_base`.

The cron `Fnchain: sync security bans and watch events` syncs bans, then new events. The Security models have not been run on a real Odoo, and their Odoo tests have not been written yet.

## Put it behind Cloudflare ([DEC-053](../../governance/decisions/DEC-053-odoo-at-console-behind-caddy-and-access.md))
Odoo stays on the VPS ([DEC-031](../../governance/decisions/DEC-031-odoo-stays-on-the-vps.md)) and is served at your console host (`CONSOLE_HOST`) by the VPS's Caddy:
1. Proxied DNS record `console` → the VPS address.
2. A zone Transform Rule (request header) for `http.host eq "console.YOUR_DOMAIN"` that sets `X-Fnchain-Origin` to a random value.
3. `caddy/console.caddy` in `/etc/caddy/sites-enabled/` with `ORIGIN_SECRET` replaced by that value (root:caddy, 640), then `caddy validate` and `systemctl reload caddy`.
4. A Cloudflare Access application for the hostname with the one-time PIN login and one Allow policy for the operators' email addresses.
5. The platform webhook skips Access: a second Access application on `console.YOUR_DOMAIN/fnchain/webhook` with a Bypass policy, and Caddy lets that one path through without the Access JWT (still only from Cloudflare, still with the origin header). Odoo rejects any webhook call without a valid `X-Fnchain-Signature`. Agents that call `/jsonrpc` use a **Service Auth** policy with a service token (`CF-Access-Client-Id`, `CF-Access-Client-Secret`).

Caddy answers 403 to any request without the header, without the Access JWT, or from outside Cloudflare. The `tunnel` profile in `docker-compose.yml` is the alternative if inbound ports ever close.

## Check
```bash
bun run --filter @fnchain/admin check            # compiles the Python and parses every XML file
bun run --filter @fnchain/admin products:check   # products.xml matches packages/pricing
```
The static check does not prove the addons load. They were also installed on a real Odoo 19 database (the official nightly source, Postgres 16) and their Odoo tests were run:
```bash
odoo -d test --addons-path=<odoo>/addons,packages/admin/addons \
  -i fnchain_admin,fnchain_theme,fnchain_revenue,fnchain_sales_ux,fnchain_workflows \
  --test-enable --test-tags /fnchain_revenue,/fnchain_workflows --stop-after-init
```
Result on 2026-12-05: install and upgrade clean, 28 tests, 0 failures. Odoo 19 rejects `<group string>` inside search views and `<delete>` of an already deleted id on upgrade; both are fixed here.

## Status
Installed and exercised on a test database with the platform webhook events replayed (accounts, a paid subscription, a top-up, an x402 settlement, a cancellation): sales orders and invoices were created, leads moved through the funnel, the revenue dashboard drew, and the screens loaded without browser errors. It has not run against the real platform, because the admin API and the webhook sender do not exist yet; they belong to the backend work.

## Scope
Customers, leads, orders and money only. No HR modules and no physical-goods modules ([DEC-025](../../governance/decisions/DEC-025-odoo-scope-no-hr-agentic-workflow.md)). The team is agentic workflows, so agents operate Odoo through its external API and automated actions.

## Not here yet
- Full accounting reports and bank reconciliation (Enterprise only, or an OCA module).
- The platform side of the contract: `GET /v1/admin/accounts|orders`, `POST /v1/admin/payment-links` and the webhook sender.
- A longer-than-3-months monthly promotion cannot be expressed in an Odoo pricelist; the platform enforces the duration.

