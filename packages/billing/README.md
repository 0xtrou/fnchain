# billing

Plans, credits and payments. Owns the `AccountDO` balance, the subscription, order, ledger, invoice, draw and benefit tables (`migrations/0100_billing.sql`, D1 `CORE`), and the Odoo outbox. No other domain writes these stores.

## Layout
- `core/` (`snapfzz-billing-core`): pure Rust, no I/O. Quotes (plans, annual discount, promotions, top-ups), wallet buckets and spend order (monthly, bonus, prepaid, overage within the cap), reservations, benefit effects, gacha (CSPRNG input passed in, pity, monthly guarantee), reward awards, period renewal and rollover, pay links, Polar signature check, the `billing.*` error registry.
- `workers/account/` (`snapfzz-billing-account`, no public route): holds only the `AccountDO` Durable Object (ADR-028). It changes only when the ledger logic changes, so billing deploys never restart it.
- `workers/billing/` (`snapfzz-billing-billing`, port 8789): the billing Worker. It binds `AccountDO` by `script_name`, as the gateway does.

## Worker routes
Public: `GET /v1/pricing`, `GET /v1/pay/{token}`, `POST /v1/pay/{token}/checkout`, `POST /v1/webhooks/polar`.
Signed in (dashboard bearer token, checked through identity): `GET /v1/billing`, `POST /v1/billing/quote|checkout|topup|cancel`, `PUT /v1/billing/cap`, `GET /v1/billing/orders|ledger|invoices`, `PUT /v1/benefits`, `POST /v1/draws/pull`, `GET /v1/draws/history`.
Admin (`SNAPFZZ_ADMIN_TOKEN`): `GET /v1/admin/orders`, `POST /v1/admin/payment-links`.
Internal (signed): `POST /internal/do/{account}/{live|test}/{call}` forwards to `AccountDO`; `GET /internal/tasks` and `POST /internal/tasks/{task_id}` list and run the periodic tasks.

Scheduled tasks (DEC-035): the platform has one cron trigger, `*/15 * * * *` on this Worker. Each tick runs the tasks of `core/src/tasks.rs` that are due, by `task_id` (`billing.periods`, `billing.odoo_flush`, and daily `billing.cleanup` and `identity.cleanup`). A new periodic job is a new entry there, never a new cron trigger; a task for another domain calls that domain's Worker with a signed internal request.
Dev (`ENVIRONMENT=dev`, `DEV_MODE=1` and `DEV_PAYMENTS=1`, all only in `.dev.vars`): `GET /dev/checkout/{order}`, `POST /dev/checkout/{order}/pay`, `POST /dev/renew`.

## Payments
Every payment arrives as a webhook handled by one code path. Polar sends signed events. The dev provider builds the same signed `order.paid` event when "Pay" is pressed. Fulfilment is idempotent on a ref (`order:{id}`, `draw:{id}:{n}`), so a retried webhook finishes the work without granting twice. A failed call never costs credits (the DO releases its reservation).

## Run locally
```bash
bun run dev:stack --detach     # builds and starts every Worker, applies migrations
bun run test:e2e
```
Single Worker: `worker-build --release` then `bunx wrangler dev` in `workers/account` and `workers/billing` (needs `.dev.vars`, see `.dev.vars.example`).

## Polar settings
Products and discounts are looked up from environment variables: `POLAR_PRODUCT_{PLAN}_{MONTH|YEAR}`, `POLAR_PRODUCT_TOPUP`, `POLAR_DISCOUNT_{PROMOTION}_{MONTH|YEAR}`. Secrets: `POLAR_ACCESS_TOKEN`, `POLAR_WEBHOOK_SECRET`. `bun scripts/polar-setup.ts` creates or updates the products, discounts and webhook in the Snapfzz Polar organization from `packages/pricing`, writes their ids to `deploy/production.json`, and sets `POLAR_WEBHOOK_SECRET` on the Worker. `POLAR_ACCESS_TOKEN` comes from `SNAPFZZ_POLAR_API_KEY` at deploy. Run it again after any price or promotion change.
