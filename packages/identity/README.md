# identity

Who is calling: people (sessions) and agents or apps (API keys).

| | |
|---|---|
| Worker | `fnchain-identity-auth` (`workers/auth`), public at `auth.<domain>` |
| Stores | D1 `core`: `account` (with `email_canonical`), `api_key`, `session`, `magic_link`, `passkey`, `passkey_challenge`, `social_identity`, `social_state` (`migrations/`); KV `KEYS` (key cache for the gateway) |
| Core | `fnchain-identity-core`: key format and HMAC hashing, signed session tokens, magic-link tokens, email checks, Google, Apple and X token checks (`social.rs`), WebAuthn checks (`passkey.rs`, `cbor.rs`) |
| Errors | `identity.*` in `core/src/errors.rs` (knowledge base in `packages/docs/generated/errors/`) |
| Contract | [`console-api.md`](../../governance/product/design/console-api.md) §3 |

## Endpoints
- Public: `POST /v1/auth/passkey/options`, `POST /v1/auth/passkey/verify`, `GET|POST /v1/passkeys`, `POST /v1/passkeys/options`, `DELETE /v1/passkeys/{id}`, `GET /v1/auth/providers`, `GET /v1/auth/social/{google|apple|x}/start`, `GET|POST /v1/auth/social/{provider}/callback` (POST is Apple's `form_post`), `POST /v1/auth/magic-link`, `POST /v1/auth/verify`, `POST /v1/auth/logout`, `GET /v1/me`, `GET|POST /v1/keys`, `POST /v1/keys/{id}/roll`, `DELETE /v1/keys/{id}`.
- Internal (signed `X-Fnchain-Internal`): `POST /internal/keys/lookup` (gateway cache miss), `GET /internal/accounts/{id}` (billing), `POST /internal/cleanup` (billing's daily `identity.cleanup` task: deletes expired sessions, links, codes, tokens and challenges).

## Rules
- Keys are `fnchain_live_` / `fnchain_test_` + 43 base62 characters. Only `HMAC-SHA256(KEY_PEPPER, key)` is stored. The secret is shown once.
- Revoking or rolling a key writes `revoked: true` into the KV cache at once. Other locations may serve the old entry until it expires (up to 5 minutes, DEC-040).
- Sessions last 12 hours. Every dashboard request checks the `session` row, so signing out takes effect at once.
- Magic links work once and last 15 minutes. Each email gets at most 5 links an hour. With `ENVIRONMENT=dev` and `DEV_MODE=1` (both only in `.dev.vars`) the link is returned as `dev_link` instead of emailed; any other environment, including a missing one, mails it or refuses.

## Secrets
`INTERNAL_SECRET`, `SESSION_SECRET` (shared with billing and read, which verify sessions), `KEY_PEPPER`, `EMAIL_API_KEY` (not in dev). Social sign-in, each optional: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `APPLE_CLIENT_ID`, `APPLE_TEAM_ID`, `APPLE_KEY_ID`, `APPLE_PRIVATE_KEY`, `X_CLIENT_ID`, `X_CLIENT_SECRET`. Turnstile: `TURNSTILE_SECRET_KEY` (required; dev uses Cloudflare's always-pass test secret), `TURNSTILE_HOSTNAMES` (comma list, default the host of `WEB_ORIGIN`), `TURNSTILE_ACTION` (default `signin`, empty turns the check off).

## Turnstile
Signing in and creating an account need a Cloudflare Turnstile token (managed widget on `/signin`). `POST /v1/auth/magic-link` takes it as `turnstile`; `GET /v1/auth/social/{provider}/start` as the `turnstile` query parameter (the web app passes the form's token on). The Worker checks it with siteverify (`fnchain-identity-core::turnstile`): `success`, hostname on the list, action, the caller's IP as `remoteip`, a 5 s timeout. A bad token is `identity.turnstile_failed` (400); a timeout or Cloudflare fault is `identity.turnstile_unavailable` (503, retryable); neither lets the request through. Not behind it: passkey sign-in (it opens an existing account with a signed challenge), `/v1/auth/verify` (needs the one-time link and the browser binding), the CLI device flow and OAuth authorize (they need a signed-in session). See MEM-048.

## Free grants (DEC-072)
Free test credits (test keys) and the free jackpot go once per mailbox, and never to an address at a disposable email provider. Such an account still signs in, buys and uses live keys.
- `fnchain_identity_core::free_grants`: `canonical_email` drops the `+tag`, and for Gmail the dots (`googlemail.com` is `gmail.com`); `is_disposable` checks the domain and its parents against `core/data/disposable-domains.json`.
- `account.email_canonical` (migration `0011_email_canonical.sql`) is written for new accounts and filled at sign-in for older ones; the oldest account of a canonical address keeps the grants.
- `POST /v1/keys` with `mode: test` answers `identity.disposable_email` or `identity.same_mailbox`; `/internal/principal` reports `free_grants` and `free_grants_block` so billing refuses a spin with `jackpot.disposable_email` or `jackpot.same_mailbox`.
- Refresh the list: `bun run identity:disposable` (source and date in the JSON; `--check` validates it), then deploy `fnchain-identity-auth`.

## Social sign-in
Google, Apple and X give a verified email; the callback links `(provider, subject)` to the account with that email (created on first sign-in), writes a one-time `magic_link` token and redirects to `{WEB_ORIGIN}/auth/callback?token=…`. Failures redirect to `{WEB_ORIGIN}/signin?error=…`. State, PKCE verifier and nonce sit in `social_state` for 10 minutes, single use. Google and Apple ID tokens are checked (RS256) against the provider's JWKS, cached in KV `KEYS` for an hour. Pure logic and tests: `core/src/social.rs`. Details and redirect URIs to register: [`console-api.md`](../../governance/product/design/console-api.md) §3.0.

## Debug
- Logs: one JSON line per request with `domain: "identity"`, path, status, error code, request id.
- `wrangler d1 execute fnchain-core --local --command "SELECT * FROM api_key"`.

## OAuth for agents
`/.well-known/oauth-authorization-server`, `POST /oauth/register|token|revoke`, `GET /v1/oauth/authorize-info`, `POST /v1/oauth/authorize`, `GET|PATCH|DELETE /v1/connections`, internal `POST /internal/tokens/lookup`. PKCE S256 only, DCR and client metadata documents. Test: `AUTH=<url> bun packages/identity/tests/oauth-flow.ts`.

## Passkeys
`POST /v1/auth/passkey/options|verify` (sign-in with a discoverable credential, answers like `/v1/auth/verify`) and, with a session, `POST /v1/passkeys/options`, `POST|GET /v1/passkeys`, `DELETE /v1/passkeys/{id}` (contract in console-api.md §3.0).
- `rp_id` is the host of `WEB_ORIGIN`, and the client origin must equal `WEB_ORIGIN` exactly. Run the web app on the origin you set (`http://localhost:3000` for passkeys in local dev; the default `127.0.0.1` also works as an RP id).
- Challenges live in `passkey_challenge`, work once, last 5 minutes, and are spent even when the rest of the check fails. Registration challenges are bound to the account that asked.
- ES256 (P-256) only, attestation `none`; the public key is stored as a SEC1 point. Checks: type, challenge, origin, rpIdHash, user presence, signature, and a sign count that must rise when either side is non-zero. User verification is requested (`preferred`) but not required.
- Sign-in failures all answer `identity.passkey_invalid`; the reason is logged as `passkey_rejected`.
