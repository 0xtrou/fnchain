# MEM-047 · Security and billing review, and Polar is not payment-ready

- Date: 2026-12-06. Source: a read-only review of the engine host forward path, the jobs Worker, logs export, the sign-in screens, the render APIs and billing, plus read-only calls to the Polar and Cloudflare APIs. Related: MEM-019, MEM-036, MEM-042, ADR-015, ADR-033, ADR-045, DEC-001, DEC-066, DEC-068.

## Polar on production (checked 2026-12-06)
- `snapfzz-billing-billing` has `POLAR_API_BASE = https://api.polar.sh`, no `DEV_PAYMENTS` and no `DEV_MODE`; its seven product ids and two discount ids equal `deploy/production.json` and the live Polar objects (`bun scripts/polar-setup.ts --check` is all ok). Prices match `packages/pricing` in integer cents: LITE 2900 / 27840, PRO 14900 / 143040, MAX 59900 / 575040, top-up a pay-what-you-want product from 1200 to 600000. The webhook `https://billing.snapfzz.com/v1/webhooks/polar` (raw, enabled, seven events) answers a bad signature with `billing.webhook_signature_invalid`.
- `POST /v1/checkouts/` with the exact body the Worker builds is accepted by the production API (201, amount 1200 USD, discount codes off).
- **The Polar organization `Snapfzz` has `status: denied` and `GET /v1/organizations/{id}/payment-status` says `payment_ready: false`.** Checkouts can be created but a real payment cannot complete until Polar approves the account (DEC-001 is still Open). Nothing in the code can fix this. The founder resubmits or appeals in the Polar dashboard; re-run the payment-status call afterwards.
- A checkout made straight on Polar has no `order_id` in its metadata, so the webhook answers "order is not ours" and grants nothing. Real payments must start from the app (`POST /v1/billing/topup`, which needs a session and the approval step).

## Fixed in this change
- A job that waited past its first 2 hour credit hold ran and settled for free, and the freed credits were spendable meanwhile. Before an attempt the jobs Worker now extends the hold (`extend` on the AccountDO) and fails the job with `jobs.hold_expired` if the hold is already gone.
- Uploads are free and were unlimited in number; one account may now hold 512 MB of unexpired uploads (`jobs.upload_quota`).
- A new Polar subscription for an account that already had one left the old Polar subscription charging with no credits for it. The old one is now cancelled at period end.
- `check_origin` accepted `http://127.0.0.1.evil.com` and `user@host` origins; it parses the authority now.
- The engine host refuses a signed route without a fresh signature header before it reads the body, and an upload-size sum that overflowed no longer passes the cap.

## Open (see the PR for the table)
- The host reads a body before it can check the signature (the signature covers the body), so a slow upload holds one of `HOST_THREADS` threads. Put `read_header`/`read_body` timeouts and `request_body max_size` on the Caddy `handle_path /engine/*` site on the VPS.
- The signature does not cover `X-Snapfzz-Api-Id`, `X-Snapfzz-Api-Version` or `X-Snapfzz-White-Label`. TLS protects them; add them to the signed message at the next wire change.
- Free test credits (100 a month) are per account, and an account needs only a mailbox. Add a disposable-domain list and a per-address cap on new accounts.
- A benefit change is allowed once per period, so one slot can collect `credits_bonus_5` at renewal and a monthly free call after it, every period. Make credit-time and free-call effects follow the pick held for the whole period if this matters.
- A refunded plan whose credits are already spent cannot be clawed back; the loss is bounded by the plan price. Polar `refund.created` and dispute events are not subscribed; `order.refunded` is.
