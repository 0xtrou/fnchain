# MEM-021 · Polar sandbox payment e2e

- Date: 2026-12-05.
- Source: building and running `bun run test:payments` (`scripts/test-payments.ts`, `tests/e2e-payments/`) against sandbox.polar.sh with Polar CLI 3.5.0 and Playwright 1.63.0.
- Related: MEM-019, `scripts/polar-setup.ts --sandbox`, `deploy/sandbox.json`, `scripts/dev.ts --polar-sandbox`.

- **Sandbox token.** `SNAPFZZ_POLAR_SANDBOX_API_KEY` is an organization access token of the sandbox org `gumpbox` (not `snapfzz`). `polar-setup.ts --sandbox` accepts any single org; production still requires `snapfzz`.
- **Webhooks reach the local stack through `polar webhook listen`.** With `POLAR_ACCESS_TOKEN` and `POLAR_ENVIRONMENT=sandbox` it runs headless, forwards every sandbox event of the org to `http://127.0.0.1:8789/v1/webhooks/polar`, and signs them like production deliveries. `--print-secret` gives the secret for `POLAR_WEBHOOK_SECRET`. A public endpoint that fails is no option: Polar disables an endpoint after 10 failed events in a row and emails every member.
- **Polar refuses customer emails on domains without mail** (`example.com`, `example.test`). The test uses `@mailinator.com` addresses.
- **The hosted checkout pays headless with Stripe's test card** 4242 4242 4242 4242, 12/34, CVC 123, and a US address (country, line1, city, postal code, state). It goes open → confirmed → succeeded in about 4 s. No captcha challenge appeared.
- **A returning customer (same `external_customer_id`) gets the saved card preselected** and no card fields; the helper submits with it.
- **A submit pressed right after filling can stall** with the button loading and the checkout still open. Waiting 1.5 s before pressing, and pressing again after 40 s, made every run pass.
- Result on 2026-12-05, two runs in a row, 6/6: PRO monthly bought and granted by `order.paid`; a call charged 1 credit and a failed call 0; a 1,000,000-credit top-up added prepaid credits; the yearly MAX checkout carried the yearly price and the year-end promotion; cancel set `cancel_at_period_end`; a 402 pay link bought a plan and the call then worked.
