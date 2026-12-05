# identity

Who is calling: people (sessions) and agents or apps (API keys).

| | |
|---|---|
| Worker | `gbx-identity-auth` (`workers/auth`), public at `auth.<domain>` |
| Stores | D1 `core`: `account`, `api_key`, `session`, `magic_link`, `social_identity`, `social_state` (`migrations/`); KV `KEYS` (key cache for the gateway) |
| Core | `gbx-identity-core`: key format and HMAC hashing, signed session tokens, magic-link tokens, email checks |
| Errors | `identity.*` in `core/src/errors.rs` (knowledge base in `packages/docs/generated/errors/`) |
| Contract | [`console-api.md`](../../governance/product/design/console-api.md) §3 |

## Endpoints
- Public: `GET /v1/auth/providers`, `GET /v1/auth/social/{google|apple|x}/start`, `GET|POST /v1/auth/social/{provider}/callback` (POST is Apple's `form_post`), `POST /v1/auth/magic-link`, `POST /v1/auth/verify`, `POST /v1/auth/logout`, `GET /v1/me`, `GET|POST /v1/keys`, `POST /v1/keys/{id}/roll`, `DELETE /v1/keys/{id}`.
- Internal (signed `X-Gbx-Internal`): `POST /internal/keys/lookup` (gateway cache miss), `GET /internal/accounts/{id}` (billing).

## Rules
- Keys are `gbx_live_` / `gbx_test_` + 43 base62 characters. Only `HMAC-SHA256(KEY_PEPPER, key)` is stored. The secret is shown once.
- Revoking or rolling a key writes `revoked: true` into the KV cache at once. Other locations may serve the old entry until KV propagates (up to 60 s).
- Sessions last 12 hours. Every dashboard request checks the `session` row, so signing out takes effect at once.
- Magic links work once and last 15 minutes. Each email gets at most 5 links an hour. With `ENVIRONMENT=dev` the link is returned as `dev_link` instead of emailed.

## Secrets
`INTERNAL_SECRET`, `SESSION_SECRET` (shared with billing and read, which verify sessions), `KEY_PEPPER`, `EMAIL_API_KEY` (not in dev). Social sign-in, each optional: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `APPLE_CLIENT_ID`, `APPLE_TEAM_ID`, `APPLE_KEY_ID`, `APPLE_PRIVATE_KEY`, `X_CLIENT_ID`, `X_CLIENT_SECRET`.

## Social sign-in
Google, Apple and X give a verified email; the callback links `(provider, subject)` to the account with that email (created on first sign-in), writes a one-time `magic_link` token and redirects to `{WEB_ORIGIN}/auth/callback?token=…`. Failures redirect to `{WEB_ORIGIN}/signin?error=…`. State, PKCE verifier and nonce sit in `social_state` for 10 minutes, single use. Google and Apple ID tokens are checked (RS256) against the provider's JWKS, cached in KV `KEYS` for an hour. Pure logic and tests: `core/src/social.rs`. Details and redirect URIs to register: [`console-api.md`](../../governance/product/design/console-api.md) §3.0.

## Debug
- Logs: one JSON line per request with `domain: "identity"`, path, status, error code, request id.
- `wrangler d1 execute gbx-core --local --command "SELECT * FROM api_key"`.

## OAuth for agents
`/.well-known/oauth-authorization-server`, `POST /oauth/register|token|revoke`, `GET /v1/oauth/authorize-info`, `POST /v1/oauth/authorize`, `GET|PATCH|DELETE /v1/connections`, internal `POST /internal/tokens/lookup`. PKCE S256 only, DCR and client metadata documents. Test: `AUTH=<url> bun packages/identity/tests/oauth-flow.ts`.
