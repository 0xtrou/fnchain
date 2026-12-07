# MEM-053 · Polar's subscription update, proration and disputes, measured on the sandbox

- Date: 2026-12-07. Source: Polar docs (`features/subscriptions/proration`, `features/subscriptions/manage`, Update Subscription API reference, `dispute.created`/`dispute.updated` webhooks, read with the Polar MCP tools) and runs on the Polar sandbox (`sandbox-api.polar.sh`, organization settings and products of `deploy/sandbox.json`). Related: ADR-049, MEM-047, MEM-050.

## Subscription update
- `PATCH /v1/subscriptions/{id}` with `product_id` and `proration_behavior`. API version `2026-10` (what billing sends) accepts `invoice`, `prorate`, `next_period` and, in preview, `reset`; `auto` needs `2027-01`. Billing always sends an explicit value.
- **`invoice`** applies now and charges at once. The order has `billing_reason: subscription_update`, `checkout_id: null`, the **new** `product_id`, and **the subscription's metadata** (so `metadata.order_id` names the subscription's first order). Two lines: `+new × S/T` ("From Dec 7 to Jan 7") and `−old × S/T` ("Remaining time on …"), each rounded to the cent; `net_amount` is their sum. Measured: LITE→PRO monthly 7 s into the period charged 12000 (14900 − 2900); PRO→MAX charged 45000. The period start and end do not change.
- **Monthly to yearly with `invoice` restarts the period**: the new line is the full yearly price (143040 for PRO), the old line the unused month (−14900), net 128140; `current_period_start` becomes now and the end a year later.
- If the charge fails the update is refused and nothing changes (docs).
- **`next_period`** charges nothing and returns `pending_update: { applies_at, product_id, … }`; `applies_at` is the current period end. `PATCH { "pending_update": null }` clears it. A new update replaces a pending one.
- **A subscription with `cancel_at_period_end` cannot be updated**: `403 AlreadyCanceledSubscription` ("This subscription is already canceled or will be at the end of the period."). Uncancel first (`cancel_at_period_end: false`).
- **Renewal on demand.** `PATCH { "current_billing_period_end": <future time> }` moves the renewal, and `pending_update.applies_at` moves with it. The sandbox renewed about 15 minutes after the new end (scheduler, not instant): a `subscription_cycle` order on the pending product (LITE, 2900) with the subscription's metadata; the subscription moved to LITE, its new period starting at the old end, `pending_update` null.
- Organization `subscription_settings` (every field required on update): `allow_multiple_subscriptions`, `proration_behavior` (default `prorate`), `benefit_revocation_grace_period`, `prevent_trial_abuse`, `allow_customer_updates`. The sandbox had `allow_multiple_subscriptions: true` from the MEM-050 round; set back to `false` and `proration_behavior: next_period` on 2026-12-07.
- Discounts carry over to the new product unless the update sends `discount_id: null` (docs). Not measured: no promotion was live.

## Refunds and disputes
- A refund of an update order right after the charge can fail with `404 RefundPaymentTransactionNotFound` for a few seconds, until the off-session payment settles.
- **Stripe's test card 4000000000000259 opens a real dispute in the sandbox**: within seconds `GET /v1/disputes/` lists it (`status: needs_response`, `amount` = the order's net, `order_id` = Polar's order id, `customer.external_id` = our account). `POST /v1/disputes/{id}/accept` settles it as `lost`. A won dispute cannot be produced on demand.
- Dispute webhooks carry only Polar's order id, not the order metadata, so billing maps Polar order ids to its orders (`provider_order`, migration 0111).
- The Polar MCP connection's API spec lists `/v1/refunds/` but no dispute endpoints; the REST API has `/v1/disputes/`.
