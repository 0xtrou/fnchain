# Console API (contract between `packages/web` and the Rust Workers)

- Status: Draft for implementation (MVP, 2026-12-05)
- Owners: `identity` (auth Worker), `billing` (billing Worker), `usage` (read Worker), `gateway` (public API)
- Used by: `packages/web` (site and dashboard), the CLI later

The web app is for people to **watch and pay** (ADR-012). Every screen in the dashboard reads and writes through the endpoints below. The web app never touches D1, KV or Durable Objects itself.

## 1. Origins and auth

| Worker | Env var in `packages/web` | Local dev | Production |
|---|---|---|---|
| `snapfzz-identity-auth` | `SNAPFZZ_AUTH_ORIGIN` | `http://127.0.0.1:8788` | `https://auth.<domain>` |
| `snapfzz-billing-billing` | `SNAPFZZ_BILLING_ORIGIN` | `http://127.0.0.1:8789` | `https://billing.<domain>` |
| `snapfzz-usage-read` | `SNAPFZZ_READ_ORIGIN` | `http://127.0.0.1:8790` | `https://app.<domain>/api` |
| `snapfzz-gateway-gateway` (public API) | `SNAPFZZ_API_ORIGIN` | `http://127.0.0.1:8787` | `https://api.<domain>` |

- The web app calls these from **server code only** (route handlers, server actions, server components).
- Signed-in calls send `Authorization: Bearer <session_token>`.
- The web app stores the session token in an HTTP-only, `Secure`, `SameSite=Lax` cookie named `snapfzz_session`. The browser never sees the token in JavaScript.
- `SNAPFZZ_MOCK=1` makes the web app answer from typed fixtures instead of calling the Workers, so every screen works before the backend is running.

## 2. Conventions

- JSON in and out. Times are RFC 3339 UTC strings.
- **USD cents** are JSON integers. Never floats. A price of $29 is `2900`.
- **Credits** ([ADR-029](../../adrs/ADR-029-credit-redenominated-to-one-cent.md)): one credit is USD 0.01. Every credit amount in a response is a **credit string** with up to three decimals: `"2999.995"`, `"0.001"`, `"3000"`. Inputs (`credits`) take a whole number of credits (`5000`) or a credit string. The backend counts integer millicredits (1 credit = 1000 mc) and converts only at this edge.
- Chain amounts (wei and so on) are decimal strings (rule 6), but the console API has none.
- Errors use the FR-GW-5 shape with the status codes from the Phase 0 design §9:
  ```json
  { "error": { "code": "invalid_input", "message": "Name is required.", "field": "name", "request_id": "req_..." } }
  ```
  The web app shows `message` as is. `401 unauthorized` sends the person to sign in.

## 3. Auth Worker (`identity`)

| Method and path | Body | Response |
|---|---|---|
| `POST /v1/auth/magic-link` | `{ "email": "a@b.com", "next": "/app" }` | `200 { "sent": true, "dev_link": "http://…/auth/callback?token=…" }`. `dev_link` is only present when the Worker runs with `ENVIRONMENT=dev` and `DEV_MODE=1`, so local sign-in works without email. Besides the 5 links an hour per email, one address may ask for 10 an hour (`429 identity.email_rate_limited`). `next` must be a same-site path: it is replaced by `/app` when it has a second leading slash, a backslash, a control or non-ASCII character, or is longer than 200 characters. |
| `POST /v1/auth/verify` | `{ "token": "…" }` | `200 { "session_token": "…", "expires_at": "…", "account": Account, "new_account": true }` |
| `GET /v1/auth/providers` | — | `200 { "providers": { "google": bool, "apple": bool, "x": bool } }`. A provider is `true` when all its secrets are set. The sign-in page shows only those buttons. |
| `GET /v1/auth/social/{google\|apple\|x}/start?next=/app` | — | `302` to the provider's authorize URL (state, PKCE, nonce stored in D1 for 10 minutes, single use). Unknown provider: `404 route_not_found`. Provider not configured: `302` to `{WEB_ORIGIN}/signin?error=…`. |
| `GET /v1/auth/social/{provider}/callback` (Apple also `POST`, form) | provider query or form | `302` to `{WEB_ORIGIN}/auth/callback?token=…&next=/app`; the page then calls `POST /v1/auth/verify` as for a magic link. Any failure: `302` to `{WEB_ORIGIN}/signin?error=<short message>`. |
| `POST /v1/auth/logout` | — | `204` |
| `PATCH /v1/me` | `{ "name": "Linh" }` or `{ "name": null }` | `200 { "account": Account }`. Added for the account page (`/app/account`). Name is at most 80 characters. |
| `GET /v1/me` | — | `200 { "account": Account }` |
| `GET /v1/keys` | — | `200 { "keys": [ApiKey] }` (newest first, revoked included) |
| `POST /v1/keys` | `{ "name": "Prod bot", "mode": "live" \| "test" }` | `201 { "key": ApiKey, "secret": "snapfzz_live_…" }`. `secret` is shown once. |
| `POST /v1/keys/{id}/roll` | — | `200 { "key": ApiKey, "secret": "…" }`. The old key stops working at once. |
| `DELETE /v1/keys/{id}` | — | `200 { "key": ApiKey }` (with `revoked_at` set) |

### 3.0 Social sign-in
Google, Apple and X only vouch for a verified email. The account is the one with that email (created on first sign-in), and the provider identity is linked in `social_identity (provider, subject)`. The callback issues a one-time `magic_link` token, so `POST /v1/auth/verify` is the only place a session starts; `new_account` is `true` there when the social sign-in created the account.

- Google: OIDC. The `id_token` is checked against Google's JWKS (RS256) for `iss`, `aud`, `exp`, `nonce` and `email_verified`.
- Apple: `form_post` response mode (the callback also accepts `POST`). The client secret is an ES256 JWT signed with the team's `.p8` key. The `id_token` is checked against Apple's JWKS. Apple's token endpoint does not document PKCE, so Apple gets state and nonce only.
- X: OAuth 2.0 with PKCE and scopes `users.read tweet.read users.email`, then `GET /2/users/me?user.fields=confirmed_email`. No confirmed email means the sign-in fails. A failed social sign-in redirects to `/signin?error=<key>` with one of `cancelled`, `expired`, `unavailable`, `no_email`, `failed`; the web app owns the texts, and any other value shows nothing. Passkey sign-in requires user verification (`user_verification: "required"`; the authenticator data must carry the UV flag).

Redirect URIs to register with each provider (`OAUTH_ISSUER` is the auth Worker's public origin; locally `http://127.0.0.1:8788`):

| Provider | Console | Redirect URI |
|---|---|---|
| Google | Cloud console, OAuth client (Web application) | `{OAUTH_ISSUER}/v1/auth/social/google/callback` |
| Apple | Developer account, Services ID, Sign in with Apple (Return URL; add the auth domain) | `{OAUTH_ISSUER}/v1/auth/social/apple/callback` |
| X | Developer portal, app, User authentication settings (Web App, confidential client; request email permission) | `{OAUTH_ISSUER}/v1/auth/social/x/callback` |

Secrets: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `APPLE_CLIENT_ID` (the Services ID), `APPLE_TEAM_ID`, `APPLE_KEY_ID`, `APPLE_PRIVATE_KEY` (the `.p8` contents), `X_CLIENT_ID`, `X_CLIENT_SECRET`.

### 3.0b Passkeys (WebAuthn)

Sign-in with a discoverable passkey (no email needed), and passkey management for a signed-in person. All byte fields are base64url without padding. `rp_id` is the host of `WEB_ORIGIN`; the browser origin must equal `WEB_ORIGIN`. Only ES256 (P-256) passkeys are accepted; attestation is `none`. Challenges are stored server-side, work once and last 5 minutes.

| Method and path | Body | Response |
|---|---|---|
| `POST /v1/auth/passkey/options` | `{}` | `200 { "challenge", "rp_id", "timeout_ms": 60000, "user_verification": "preferred" }`. No `allowCredentials`: the browser picks a discoverable credential. |
| `POST /v1/auth/passkey/verify` | `{ "id", "raw_id", "type": "public-key", "response": { "client_data_json", "authenticator_data", "signature", "user_handle" } }` | `200` the same as `POST /v1/auth/verify` (`new_account` is always `false`). `401 identity.passkey_invalid` for every failed check, so clients learn nothing about which one. |
| `POST /v1/passkeys/options` | `{}` (session) | `200 { "challenge", "rp_id", "rp_name": "Snapfzz", "timeout_ms", "user_verification", "user": { "id", "name", "display_name" }, "exclude_credentials": ["<credential id>"] }` |
| `POST /v1/passkeys` | `{ "name"?, "id", "raw_id", "type": "public-key", "response": { "client_data_json", "attestation_object", "transports"? } }` (session) | `201 { "passkey": Passkey }`. `400 identity.passkey_registration_invalid`, `409 identity.passkey_already_registered`, `409 identity.too_many_passkeys` (20 per account). `name` defaults to `Passkey`, at most 60 characters. |
| `GET /v1/passkeys` | — (session) | `200 { "passkeys": [Passkey] }` (newest first) |
| `DELETE /v1/passkeys/{id}` | — (session) | `200 { "deleted": true }`, or `404 identity.passkey_not_found` |

```ts
type Passkey = { id: string; name: string; created_at: string; last_used_at: string | null };
```

### 3.1 OAuth for MCP apps and connected apps

The MCP server (ADR-022) is an OAuth 2.1 resource server. When a client such as Claude or ChatGPT connects, its authorization request lands on the web app at `/oauth/authorize?client_id&redirect_uri&scope&state&code_challenge&code_challenge_method&response_type&resource`. The page signs the person in if needed, shows what the app asks for, lets them set a daily spend limit, and sends the browser back to the app. The auth Worker validates `client_id`, `redirect_uri` and PKCE, and issues the code. The web app only passes values through.

| Method and path | Body | Response |
|---|---|---|
| `GET /v1/oauth/authorize-info?{params}` | — | `200 OAuthClientInfo`. `400 invalid_input` with `field: "redirect_uri"` when the redirect is not allowed. |
| `POST /v1/oauth/authorize` | the same params plus `{ "decision": "allow" \| "deny", "daily_limit_usd_cents": 500 \| null }` | `200 { "redirect_url": "…?code=…&state=…" }`, or `…?error=access_denied&state=…` for `deny`. The web app redirects the browser to it. |
| `GET /v1/connections` | — | `200 { "connections": [Connection] }` (newest first, disconnected included) |
| `PATCH /v1/connections/{id}` | `{ "daily_limit_usd_cents": 500 \| null }` | `200 { "connection": Connection }` |
| `DELETE /v1/connections/{id}` | — | `200 { "connection": Connection }` (with `revoked_at` set). Its tokens stop working at once. |

```ts
type OAuthClientInfo = { client_id: string; client_name: string; verified: boolean;
  client_kind: "dcr" | "cimd" | "first_party"; warning: string | null; // set when the app registered itself: shown on the consent page
  redirect_host: string;
  scopes: { id: string; label: string; description: string }[] };
type Connection = { id: string; client_id: string; client_name: string; scopes: string[];
  daily_limit_usd_cents: number | null; spent_today_usd_cents: number;
  created_at: string; last_used_at: string | null; revoked_at: string | null };
```
Scopes: `apis` (search and call APIs), `usage` (read usage and balance), `pay_links` (create payment links), `console` (manage the account from the Snapfzz CLI; only the built-in client `snapfzz-cli` may ask for it, ADR-036). The daily limit is checked by the gateway before each call and returns `insufficient_credits`-class errors with a `pay_url` when reached (DEC-013).

The magic link points to the web app: `{WEB_ORIGIN}/auth/callback?token=…&next=/app`. That page calls `POST /v1/auth/verify`, sets the cookie and redirects to `next`.

```ts
type Account = { id: string; email: string; name: string | null; created_at: string };
type ApiKey = { id: string; name: string; prefix: string; mode: "live" | "test";
  created_at: string; last_used_at: string | null; revoked_at: string | null };
```

### 3.2 The Snapfzz CLI and approvals (ADR-036)
The CLI signs in through the OAuth flow above as the built-in client `snapfzz-cli` (redirect `http://127.0.0.1:<any port>/callback`, PKCE) with scopes `apis usage console`. Consent stays on the website. With the `console` scope its access token (`snapfzzo_…`) is accepted wherever a session is, with two limits:
- **Website only** (`403 identity.session_required`): approving requests, the OAuth consent, adding passkeys, signing out.
- **Needs an approval** (`403 identity.approval_required`): `POST /v1/keys`, `POST /v1/keys/{id}/roll`, `DELETE /v1/keys/{id}`, `PATCH|DELETE /v1/connections/{id}`, `DELETE /v1/passkeys/{id}`, `POST /v1/billing/checkout|topup|cancel`. The CLI files a request, the person approves it on `{WEB_ORIGIN}/app/approvals/{id}`, and the CLI sends the same call again with `Snapfzz-Approval: <id>`. The call must match the request field for field; the approval works once (`403 identity.approval_invalid` otherwise).

| Method and path | Body | Response |
|---|---|---|
| `POST /v1/approvals` | `{ "action": "keys.create", "payload": { "name": "ci", "mode": "test" } }` (CLI token only) | `201 { "approval": Approval }`. At most 20 pending per account (`429 identity.too_many_approvals`). A website session gets `409 conflict`: it changes things directly. |
| `GET /v1/approvals` | — | `200 { "approvals": [Approval] }`, latest 50 |
| `GET /v1/approvals/{id}` | — | `200 { "approval": Approval }`, or `404 identity.approval_not_found` |
| `POST /v1/approvals/{id}/approve` | `{}` (session only) | `200 { "approval": Approval }`; the CLI then has 10 minutes to use it. `409 identity.approval_not_pending` when it is not pending, expired or its connection was disconnected. |
| `POST /v1/approvals/{id}/deny` | `{}` (session only) | `200 { "approval": Approval }` |
| `DELETE /v1/approvals/{id}` | — | `200 { "approval": Approval }` with `status: "cancelled"`; the CLI cancels only its own |

Actions and payloads: `keys.create {name, mode}`, `keys.roll {id}`, `keys.revoke {id}`, `connections.update {id, daily_limit_usd_cents}`, `connections.revoke {id}`, `passkeys.delete {id}`, `billing.checkout {plan_id, billing}`, `billing.topup {credits}`, `billing.cancel {}`.
```ts
type Approval = { id: string; action: string; summary: string; payload: Record<string, unknown>;
  status: "pending" | "approved" | "denied" | "used" | "cancelled" | "expired";
  connection: { id: string; name: string | null };
  created_at: string; expires_at: string; decided_at: string | null; used_at: string | null; url: string };
```
`GET /v1/me` also returns `auth`: `{ "via": "session" }` or `{ "via": "cli", "connection_id", "scopes", "expires_at" }`.

## 4. Billing Worker (`billing`)

### 4.1 Public (no session)
| Method and path | Response |
|---|---|
| `GET /v1/pricing` | `200 Pricing`: the three plans with computed prices (annual discount and any live promotion applied), credit tiers, benefits, draw odds and rewards. It is built from `packages/pricing/*.json`. The web app MAY import those JSON files at build time instead, but prices shown at checkout come from `POST /v1/billing/quote`. |
| `GET /v1/pay/{token}` | `200 PayLink`: what a `pay_url` is for (plan upgrade or top-up), the amount and the account email with the middle hidden (`a***@b.com`). `404` if it has expired. |
| `POST /v1/pay/{token}/checkout` | `200 { "checkout_url": "…" }` |
| `GET /v1/jackpot` | `200 Jackpot` (DEC-070, ADR-046). Public; with a valid session or CLI token it adds `you`. API keys and bad tokens get the public view. |

### 4.1b Free jackpot (DEC-070)
| Method and path | Who | Response |
|---|---|---|
| `POST /v1/jackpot/spin` | A website session (human pot) or the Snapfzz CLI token (agent pot). Optional body `{ "pot": "human" \| "agent" }` must match. Optional header `Idempotency-Key` (up to 64 of `A-Za-z0-9_-`): the same key returns the same spin. | `200 { "spin": { id, pot, channel, prize, credits, rarity, created_at, expires_at, pot_remaining }, "you": { spins_left_today, next_spin_at }, "replayed": bool }`. `credits` is what was granted (less than `prize` when the pot ran low). Errors: `429 jackpot.cooldown \| jackpot.daily_limit \| jackpot.ip_limit` (`retry_after_s`, `next_spin_at`), `410 jackpot.pot_empty \| jackpot.closed`, `403 jackpot.email_not_verified \| jackpot.wrong_channel`. |

```ts
type Jackpot = { id: string; name: string; open: boolean; starts_at: string; ends_at: string | null;
  daily_spins: number; cooldown_minutes: number; credit_expiry_hours: number;
  total: { total: Credits; remaining: Credits };
  pots: { id: "human" | "agent"; name: string; channel: "web" | "cli"; total: Credits; remaining: Credits; empty: boolean }[];
  prizes: { credits: Credits; weight: number; rarity: string }[];
  recent: { winner: string /* a•••@g••• */; credits: Credits; pot: string; created_at: string }[];
  you: { channel: "web" | "cli"; pot: string | null; email_verified: boolean; spins_left_today: number;
    next_spin_at: string | null; wins: { id: string; pot: string; prize: Credits; credits: Credits;
    created_at: string; expires_at: string }[] /* credits not expired yet */ } | null };
```

### 4.2 Signed in
| Method and path | Body | Response |
|---|---|---|
| `GET /v1/billing` | — | `200 BillingState` |
| `POST /v1/billing/quote` | `{ "plan_id": "pro", "billing": "month" \| "year" }` | `200 Quote` |
| `POST /v1/billing/checkout` | same as quote | `200 { "checkout_url": "…", "order_id": "ord_…", "quote": Quote }`. The web app redirects the browser to `checkout_url`. After payment the provider sends the person to `{WEB_ORIGIN}/app/billing?order=ord_…`. For an account with a plan in force: `409 billing.has_subscription` (use plan-change, ADR-049). |
| `GET /v1/billing/plan-change/quote?plan_id=pro&billing=month` | — | `200 PlanChangeQuote`. `409 no_subscription` without a plan, `409 billing.already_subscribed` for the same plan and period. |
| `POST /v1/billing/plan-change` | same as quote | `200 BillingState & { plan_change: { id, direction, status, charge_usd_cents, extra_credits, applies_at } }`. An upgrade is charged to the saved card now and switches the plan now; its extra credits arrive with Polar's webhook. A downgrade is `scheduled_change`. `503 billing.plan_change_failed` when Polar refused (nothing changed). |
| `DELETE /v1/billing/plan-change` | — | `200 BillingState`: the scheduled downgrade is dropped. `404 billing.no_scheduled_change`. |
| `POST /v1/billing/topup` | `{ "credits": 5000 }` (whole credits, in `topup.step_credits` steps) | `200 { "checkout_url": "…", "order_id": "…", "amount_usd_cents": 6000 }` |
| `POST /v1/billing/cancel` | — | `200 BillingState` (`cancel_at_period_end: true`) |
| `GET /v1/billing/orders` | — | `200 { "orders": [Order] }` |
| `PUT /v1/benefits` | `{ "selected": ["wallet_x2", "rate_x2"] }` | `200 BillingState`. `403 forbidden_tier` for a benefit above the plan, `400 invalid_input` for too many. |
| `POST /v1/draws/pull` | `{ "count": 1 }` (1 up to the pulls available) | `200 { "pulls": [Pull], "draws": DrawState }` |
| `GET /v1/draws/history` | — | `200 { "pulls": [Pull] }` (newest first, 100 max) |

In local dev the billing Worker uses the `dev` payment provider: `checkout_url` is a page on the billing Worker (`/dev/checkout/{order_id}`) with a "Pay" button that completes the order through the same webhook code as Polar.

```ts
type Credits = string; // "2999.995": up to three decimals, never a float
type Plan = { id: "lite" | "pro" | "max"; name: string; credits_month: Credits; rate_limit_rps: number;
  benefit_slots: number; gacha_pulls_month: number; gacha_monthly_guarantee: string | null;
  tiers_allowed: string[]; priority_queue: boolean; sla: number | null;
  price: { month_usd_cents: number; year_usd_cents: number; year_per_month_usd_cents: number } };
type Promotion = { id: string; name: string; starts_at: string; ends_at: string;
  offers: { billing: "month" | "year"; percent_off: number; duration_months: number }[] };
type Pricing = { plans: Plan[]; annual: { discount_pct: number; extra_benefit_slots: number; gacha_pulls_multiplier: number };
  tiers: { id: string; credits: Credits | null; quoted: boolean }[];
  benefits: { id: string; name: string; description: string; min_plan: string; available: boolean }[];
  draws: { rarities: { id: string; name: string; weight: number; color: string }[];
    rewards: { id: string; rarity: string; name: string }[]; legendary_hard_pity: number };
  promotions: Promotion[] };

type Quote = { plan_id: string; billing: "month" | "year"; list_usd_cents: number; discount_usd_cents: number;
  total_usd_cents: number; promotion_id: string | null; promotion_months: number | null; credits_month: Credits };

// No overage (DEC-050): calls stop with `insufficient_credits` when the balance is empty.
type Balance = { monthly: number; bonus: number; prepaid: number; total: number;
  period_end: string | null };
type PlanChangeQuote = { direction: "upgrade" | "downgrade"; plan_id: string; billing: "month" | "year";
  from: { plan_id: string; billing: "month" | "year" }; resumes_plan: boolean; applies_at: string;
  charge_usd_cents: number; extra_credits: Credits; new_period: boolean; period_end: string };
type BillingState = {
  subscription: { plan_id: "lite" | "pro" | "max"; billing: "month" | "year"; status: "active" | "past_due" | "canceled";
    period_start: string; period_end: string; cancel_at_period_end: boolean } | null;  // null: no plan in force (ADR-049)
  scheduled_change: { plan_id: string; billing: "month" | "year"; from: string } | null;  // downgrade at renewal
  balance: Balance;          // live keys
  test_balance: Balance;     // test keys: a fixed monthly grant, no billing
  benefits: { slots: number; selected: string[]; trials: { benefit: string; until: string }[]; can_change: boolean };
  draws: DrawState;
  free_calls: { scope: string; remaining: number; until: string | null }[] };
type DrawState = { pulls_available: number; pity: number; legendary_hard_pity: number; guarantee: string | null };
type Pull = { id: string; created_at: string; rarity: string; reward: { id: string; name: string };
  pity_before: number; pity_after: number; guaranteed: boolean };
type Order = { id: string; kind: "subscription" | "topup"; status: "pending" | "paid" | "failed";
  plan_id: string | null; billing: string | null; credits: Credits | null; total_usd_cents: number; created_at: string };
type PayLink = { token: string; kind: "upgrade" | "topup"; plan_id: string | null; credits: Credits | null;
  amount_usd_cents: number; account_email_hint: string; expires_at: string };
```

## 5. Read Worker (`usage`)

| Method and path | Response |
|---|---|
| `GET /v1/usage?days=30&mode=live` | `200 { "days": [{ "date": "2026-12-05", "calls": 120, "failed": 3, "credits": "0.118" }], "by_api": [{ "api_id": "evm.tx.decode", "calls": 80, "credits": "0.08" }], "by_key": [{ "key_id": "key_…", "calls": 100, "credits": "0.098" }], "totals": { "calls": 120, "failed": 3, "credits": "0.118" } }` |
| `GET /v1/usage/calls?limit=50&mode=live` | `200 { "calls": [{ "ts": "…", "request_id": "req_…", "api_id": "…", "key_id": "…", "status": 200, "credits": "0.001", "latency_ms": 12 }] }` |

Usage appears about one minute after the call (the indexer window). The balance in `GET /v1/billing` is live.

## 6. Public API (gateway)

The dashboard does not call it. The docs and the home page show examples against it:

```bash
curl -s https://api.<domain>/v1/evm/tx/decode \
  -H "Authorization: Bearer $SNAPFZZ_KEY" -H "Content-Type: application/json" \
  -d '{"tx":"0x02f8…"}'
```

Responses carry `X-Request-Id`, `X-Credits-Used` and `X-Credits-Remaining` (credits, up to three decimals: `0.001`).

## 7. Admin API and webhooks (for the Odoo admin, ADR-023)

Used only by `packages/admin`. Not called by the web app.

**Admin API** (the billing Worker, `snapfzz-billing-billing`, which reads accounts from the shared D1). Auth: `Authorization: Bearer <service token>`, a secret the Workers hold as `SNAPFZZ_ADMIN_TOKEN`. Read-only. Lists are paged by an opaque `cursor`.

| Method and path | Response |
|---|---|
| `GET /v1/admin/accounts?updated_since=<rfc3339>&cursor=&limit=200` | `200 { "accounts": [AdminAccount], "next_cursor": "…" \| null }`. An account is listed when it was created, or its plan changed, after the position; oldest first. At most 200 a page. |
| `GET /v1/admin/orders?updated_since=<rfc3339>&cursor=&limit=200` | `200 { "orders": [AdminOrder], "next_cursor": "…" \| null }` |

| `POST /v1/admin/payment-links` | `200 { "pay_url": "…", "expires_at": "…" }`. Body `{ "account_id": "acc_…", "plan_id": "pro", "billing": "year" }` for a plan, or `{ "account_id": "acc_…", "credits": 5000 }` (whole credits) for a top-up. The Worker creates the Polar checkout. Used by Odoo's "Create payment link" button. |

```ts
type AdminAccount = { id: string; email: string; name: string | null; created_at: string;
  plan_id: "lite" | "pro" | "max" | null; billing: "month" | "year" | null; status: "active" | "past_due" | "canceled";
  credits_left: number; /* whole credits, rounded down: Odoo keeps integers */ keys_active: number; last_call_at: string | null;
  utm?: { source?: string; medium?: string; campaign?: string } };
type AdminOrder = Omit<Order, "credits"> & { account_id: string; credits: number | null /* whole credits */ };
type X402Settlement = { id: string; payer: string; chain: string; asset: string; calls: number;
  amount_usd_cents: number; day: string; tx: string | null };
```

**Webhook** (platform to Odoo): `POST {ODOO}/snapfzz/webhook`, JSON body `{ "id": "evt_…", "type": "…", "created_at": "…", "data": {…} }`, header `X-Snapfzz-Signature: sha256=<hex HMAC-SHA256 of the raw body with the shared secret>`. The `id` makes delivery idempotent: Odoo ignores an id it has seen. Odoo is behind Cloudflare Access (DEC-031), so the sender also sends `CF-Access-Client-Id` and `CF-Access-Client-Secret` (a service token). Odoo answers `200` when it accepted the event and `401` for a bad signature. The platform retries any other status with backoff.

| `type` | `data` |
|---|---|
| `account.created` | `{ "account": AdminAccount }` |
| `key.created` | `{ "account": AdminAccount }` |
| `usage.first_call` | `{ "account": AdminAccount }` |
| `order.paid` | `{ "account": AdminAccount, "order": AdminOrder }` |
| `subscription.canceled` | `{ "account": AdminAccount }` |
| `x402.settled` | `{ "settlement": X402Settlement }`. One event per payer and day: the platform aggregates the calls a wallet paid for with x402 (ADR-015). No account is involved. |

Each event moves the account's lead in the CRM pipeline: New signup, Key created, First API call, Paid, Cancelled.

**Security admin API** (ADR-033, `snapfzz-security-security`, reached through the gateway at `api.…/v1/admin/security/*`). Auth is the same `Authorization: Bearer <SNAPFZZ_ADMIN_TOKEN>`. It is compared in constant time, and a Worker without the secret refuses every call (`security.admin_unauthorized`, 401). Unlike the routes above, these routes write. Every change rebuilds the ban snapshot in KV and answers with `snapshot` (`{built_at, counts, settings}`). Lists are paged by `cursor` (`limit` defaults to 50, at most 200).

| Method and path | Response |
|---|---|
| `GET /v1/admin/security/bans?kind=&cursor=&limit=` | `200 { "bans": [SecurityBan], "next_cursor": "…" \| null }`, oldest first |
| `POST /v1/admin/security/bans` | Body `{ "kind": "ip" \| "fp" \| "email" \| "email_domain" \| "account", "value": "…", "note"?: "…", "created_by": "…" }`. `201 { "ban": SecurityBan, "snapshot": {…} }`; `200` with the existing ban when `(kind, value)` is already banned. A bad value is `invalid_request`. |
| `DELETE /v1/admin/security/bans/{id}?removed_by=` | `200 { "removed": "ban_…", "snapshot": {…} }`; unknown id `security.ban_not_found` (404) |
| `GET /v1/admin/security/events?since=<ms>&ip=&fp=&signature=&cursor=&limit=` | `200 { "events": [SecurityEventRow], "next_cursor": "…" \| null }`, oldest first; at most one of `ip`, `fp`, `signature` |
| `GET /v1/admin/security/settings` | `200 { "hard_ban": bool, "auto_watch": bool, "updated_by": "…" \| null, "updated_at": ms }` |
| `PUT /v1/admin/security/settings` | Body `{ "hard_ban"?: bool, "auto_watch"?: bool, "updated_by": "…" }`. `200` with the settings and `snapshot` |
| `POST /v1/admin/security/snapshot` | Rebuilds the snapshot from D1. `200 { "built_at", "counts", "settings" }` |

```ts
type SecurityBan = { id: string; kind: string; value: string; note: string | null; created_by: string; created_at: number /* ms */ };
type SecurityEventRow = { id: string; created_at: number; surface: "api" | "mcp" | "auth" | "billing" | "usage" | "status" | "web";
  kind: "severe" | "burst"; signature_id: string; signature_label: string; ip: string | null; fp: string | null;
  browser_like: boolean; ban_candidate: boolean; cross_site: boolean; status: number; method: string;
  path: string /* secrets redacted */; network: object; components: object; headers: object /* redacted */ };
```

## 8. Changes
Change this contract in the same PR as the code on both sides.
- 2026-12-06: free jackpot (DEC-070, ADR-046). `GET /v1/jackpot` (public) and `POST /v1/jackpot/spin` (§4.1b). Identity's `/internal/principal` adds `account.email_verified`.
- 2026-12-06: Snapfzz CLI (ADR-036). `console` scope for the built-in `snapfzz-cli` client, approvals (§3.2), `auth` in `GET /v1/me`. Usage, billing and feedback accept a CLI token for reads; billing plan changes, top-ups and cancels need an approval.
- 2026-12-06: security admin API (ADR-033). Every public route can now answer `security.banned` (403), `security.refused` (403, only with hard ban on) or `security.too_many_requests` (429, `retry_after_s`). Sign-in, OAuth, feedback and unknown-key bursts answer `security.too_many_requests` instead of `rate_limited`.
