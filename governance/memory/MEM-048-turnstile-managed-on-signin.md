# MEM-048 · Turnstile on sign-in: what was checked in Cloudflare's docs, and the choices that follow

- Date: 2026-12-06. Source: developers.cloudflare.com/turnstile (server-side validation, client-side rendering, content security policy, testing), read the same day. Related: ADR-033, DEC-049, ADR-020.

## Verified
- **Siteverify:** `POST https://challenges.cloudflare.com/turnstile/v0/siteverify`, form-urlencoded or JSON. Fields: `secret`, `response`, optional `remoteip` and `idempotency_key`. Reply: `success`, `challenge_ts`, `hostname`, `action`, `cdata`, `error-codes`.
- **Tokens:** valid 300 s, at most 2048 characters, one validation. A replay gets `timeout-or-duplicate`; Cloudflare targets rejecting 99% of repeats made 5 s or more after the first success, so the single use is strong but not exact.
- **Error codes:** `missing-input-secret`, `invalid-input-secret`, `missing-input-response`, `invalid-input-response`, `bad-request`, `timeout-or-duplicate`, `internal-error`.
- **Explicit rendering:** script `https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit`; `turnstile.render(el, opts)`, `reset(id)`, `remove(id)`. Options used: `sitekey`, `action`, `theme` (auto/light/dark), `size` (normal/flexible/compact), `appearance` (always/execute/interaction-only), the callbacks.
- **CSP:** `script-src` and `frame-src` need `https://challenges.cloudflare.com`; `connect-src 'self'` only for pre-clearance.
- **Test keys:** sitekey `1x00000000000000000000AA` (passes, visible), `2x00000000000000000000AB` (fails), `3x00000000000000000000FF` (forces a challenge); secret `1x0000000000000000000000000000000AA` (passes), `2x0000000000000000000000000000000AA` (fails), `3x0000000000000000000000000000000AA` (duplicate). **A pass with a test secret reports hostname `example.com` and no action or cdata.**
- **Seen in a browser (2026-12-06):** with the always-pass sitekey and `appearance: interaction-only` the widget stays 0 px high and still returns a token; with the `3x...FF` key it shows a 72 px "Verify you are human" box (flexible, full width at 390 px; compact, 150 px, at 360 px).
- **Not stated in the docs read:** the minimum widget width and the `refresh-expired` and `retry` defaults.

## Choices
- **Where:** `POST /v1/auth/magic-link` (also creates the account at verify) and `GET /v1/auth/social/{provider}/start` (creates the account at the callback). Both check the token in the auth Worker, after cheap input checks and the per-address rate limit and before anything is stored or mailed. The Next server action and route only pass the token on.
- **Not behind it:** passkey sign-in (no account is created; a signed challenge is needed), `/v1/auth/verify` (one-time link plus browser binding), the CLI device flow and OAuth authorize (signed-in session).
- **Fail closed:** a missing or rejected token is `identity.turnstile_failed`; a timeout, network error, non-200 or `internal-error` is `identity.turnstile_unavailable` (retryable); a bad secret is `internal`. The Worker without `TURNSTILE_SECRET_KEY` refuses.
- **Dev:** `scripts/dev.ts` writes the test secret, `TURNSTILE_HOSTNAMES=localhost,127.0.0.1,example.com` and an empty `TURNSTILE_ACTION` (no action check), because of the test-key reply above. Production checks hostname and action `signin`.
- **Site key at run time:** `lib/turnstile.ts` reads `NEXT_PUBLIC_TURNSTILE_SITE_KEY` by name, so the Worker variable in `deploy/production.json` works without a rebuild.
- **Social buttons are form POSTs** (`/auth/social/{provider}`) so the token is not in a link; the route redirects with the token as a query parameter to the Worker, which spends it at once.
- **Widget:** managed, `interaction-only` (invisible until Cloudflare needs a click), `flexible` width, `compact` when the card body is under 300 px, theme from the site's toggle, drawn again when it changes, reset after every server answer.
