# billing

Plans, credits and payments. Owns the `AccountDO` balance, the subscription, order, ledger, invoice, draw, benefit and free jackpot tables (`migrations/0100_billing.sql`, D1 `CORE`), and the Odoo outbox. No other domain writes these stores.

## Layout
- `core/` (`fnchain-billing-core`): pure Rust, no I/O. Quotes (plans, annual discount, promotions, top-ups), wallet buckets and spend order (monthly, bonus, prepaid; no overage, DEC-050), reservations, benefit effects, gacha (CSPRNG input passed in, pity, monthly guarantee), reward awards, period renewal and rollover, pay links, Polar signature check, the `billing.*` error registry.
- `workers/account/` (`fnchain-billing-account`, no public route): holds only the `AccountDO` Durable Object (ADR-028). It changes only when the ledger logic changes, so billing deploys never restart it.
- `workers/billing/` (`fnchain-billing-billing`, port 8789): the billing Worker. It binds `AccountDO` by `script_name`, as the gateway does.

## Worker routes
Public: `GET /v1/pricing`, `GET /v1/jackpot`, `GET /v1/pay/{token}`, `POST /v1/pay/{token}/checkout`, `POST /v1/webhooks/polar`.
Free jackpot (DEC-070, ADR-046): `POST /v1/jackpot/spin` from a website session (human pot) or the Fnchain CLI (agent pot). The AccountDO orders an account's spins (`do_account/jackpot.rs`, table `jackpot_log`); the pots and won spins are D1 `jackpot_pot` and `jackpot_spin` (`migrations/0110_jackpot.sql`), changed by one batch per spin (`core/src/jackpot.rs`, `sql`; tested by `scripts/jackpot-sql.test.ts`). Config: `packages/pricing/jackpot.json`.
Signed in (dashboard bearer token, checked through identity): `GET /v1/billing`, `POST /v1/billing/quote|checkout|topup|cancel`, `GET /v1/billing/plan-change/quote`, `POST|DELETE /v1/billing/plan-change` (ADR-049), `GET /v1/billing/orders|ledger|invoices`, `PUT /v1/benefits`, `POST /v1/draws/pull`, `GET /v1/draws/history`.
Admin (`FNCHAIN_ADMIN_TOKEN`): `GET /v1/admin/orders`, `POST /v1/admin/payment-links`.
Internal (signed): `POST /internal/do/{account}/{live|test}/{call}` forwards to `AccountDO`; `GET /internal/tasks` and `POST /internal/tasks/{task_id}` list and run the periodic tasks.

Scheduled tasks (DEC-035): the platform has one cron trigger, `*/15 * * * *` on this Worker. Each tick runs the tasks of `core/src/tasks.rs` that are due, by `task_id` (`billing.periods`, `billing.odoo_flush`, and daily `billing.cleanup` and `identity.cleanup`). A new periodic job is a new entry there, never a new cron trigger; a task for another domain calls that domain's Worker with a signed internal request.
Dev (`ENVIRONMENT=dev`, `DEV_MODE=1` and `DEV_PAYMENTS=1`, all only in `.dev.vars`): `GET /dev/checkout/{order}`, `POST /dev/checkout/{order}/pay`, `POST /dev/renew`.

## Payments
Every payment arrives as a webhook handled by one code path.
A customer has one Polar subscription (ADR-049). A first plan is a checkout; a plan change is Polar's subscription update (`plan_change.rs`): an upgrade now with `proration_behavior: invoice`, whose `subscription_update` order grants the extra credits after the amount is checked against `core/src/plan_change.rs`; a downgrade with `next_period`, applied by the cycle order on the new product. Refunds (`refund.rs`) and disputes (`dispute.rs`) find our order through `provider_order` (migration `0111_plan_change.sql`). Polar sends signed events. The dev provider builds the same signed `order.paid` event when "Pay" is pressed. Fulfilment is idempotent on a ref (`order:{id}`, `draw:{id}:{n}`), so a retried webhook finishes the work without granting twice. A failed call never costs credits (the DO releases its reservation).

## Run locally
```bash
bun run dev:stack --detach     # builds and starts every Worker, applies migrations
bun run test:e2e
```
Single Worker: `worker-build --release` then `bunx wrangler dev` in `workers/account` and `workers/billing` (needs `.dev.vars`, see `.dev.vars.example`).

## Polar settings
Products and discounts are looked up from environment variables: `POLAR_PRODUCT_{PLAN}_{MONTH|YEAR}`, `POLAR_PRODUCT_TOPUP`, `POLAR_DISCOUNT_{PROMOTION}_{MONTH|YEAR}`. Secrets: `POLAR_ACCESS_TOKEN`, `POLAR_WEBHOOK_SECRET`. `bun scripts/polar-setup.ts` creates or updates the products, discounts and webhook in the Fnchain Polar organization from `packages/pricing`, writes their ids to `the deploy config (deploy/example.json)`, and sets `POLAR_WEBHOOK_SECRET` on the Worker. `POLAR_ACCESS_TOKEN` comes from `FNCHAIN_POLAR_API_KEY` at deploy. Run it again after any price or promotion change.
