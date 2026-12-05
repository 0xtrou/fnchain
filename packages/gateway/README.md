# gateway

The public API (`/v1/...`): one door for every functional API.

| | |
|---|---|
| Worker | `snapfzz-gateway-gateway` (`workers/gateway`), port 8787, public at `api.<domain>` |
| Stores | none of its own. Reads KV `KEYS`; calls the AccountDO (billing) and domain Workers; writes one raw event per request to Queue `EVENTS` |
| Core | `snapfzz-gateway-core`: key parsing, route → plan (version, price, binding), AccountDO protocol types, response headers, raw event, CORS. Pure |
| Errors | platform codes only (`missing_key`, `invalid_key`, `route_not_found`, …); domain and billing errors pass through as sent |
| Contract | [`internal-contracts.md`](../../governance/product/design/internal-contracts.md) §3 to §6 |

## Lifecycle (one request)
1. CORS preflight, fresh request id (also the raw event id), `Content-Length` ≤ 1 MB.
2. Route with `Catalog::get().route` (unknown → `route_not_found`).
3. Key: `Authorization: Bearer snapfzz_live_|snapfzz_test_…` → `HMAC(KEY_PEPPER, key)` → KV `key:<hash>`, on a miss identity `POST /internal/keys/lookup`. Missing → `missing_key`; unknown, revoked, or mode not matching the prefix → `invalid_key`.
4. Version: `Snapfzz-Version` (or the default major) with today's date; deprecated majors add `Deprecation` and `Sunset`. Price = the version's `credit_tier` from `packages/pricing`.
5. Body: JSON (POST) or the query string (GET).
6. `POST /reserve` on AccountDO `{account_id}:{mode}`.
7. `POST /internal/call` on the domain binding (`CHAIN_EVM`, …, `UTIL`), signed, with `X-Snapfzz-Api-Id` and `X-Snapfzz-Api-Version`. A Worker that does not answer in `UPSTREAM_TIMEOUT_MS` (30 s) counts as failed.
8. After the response (`ctx.wait_until`): `/commit` on 2xx, `/release` otherwise, then one `RawEvent` to `EVENTS`. A failed call never costs credits.

Every response has `X-Request-Id`, `X-Credits-Used`, `X-Feedback-Url`; success adds `X-Api-Version`; once the account has been reached, `X-Credits-Remaining`. Error bodies carry `error.request_id` and `error.feedback_url`.

`/v1/feedback/*` is forwarded as is to the `FEEDBACK` binding. `GET /health`.

## Raw events
One event for every request that carried a valid key, whether it succeeded or not (status, `error_code`, `credits_list`, lease id). Requests that fail before the account is known (no key, bad key, unknown route) have no account to bill and send none. `channel` is `mcp` or `x402` only when `X-Snapfzz-Channel` arrives with a valid internal signature.

## Local stack and proof
The stubs in `workers/gateway/dev/` are for development only and are never deployed: an account stub (`snapfzz-billing-account`, an AccountDO that follows contract §3 and collects the raw events) and an EVM stub (`snapfzz-evm-chain`, with switches for failure paths). Identity and feedback run for real.

```bash
cd packages/gateway/workers/gateway
for d in ../../../identity/workers/auth ../../../feedback/workers/feedback; do (cd $d && worker-build --release); done
cp .dev.vars.example .dev.vars
for d in billing-stub evm-stub identity feedback; do cp dev/$d/.dev.vars.example dev/$d/.dev.vars; done
bun dev/seed.ts                    # migrations, one account, test/live/revoked keys, a session
bunx wrangler dev -c wrangler.toml -c dev/billing-stub/wrangler.toml -c dev/evm-stub/wrangler.toml \
  -c dev/identity/wrangler.toml -c dev/feedback/wrangler.toml --port 8787 --persist-to .dev-state \
  --var UPSTREAM_TIMEOUT_MS:3000
bun dev/smoke.ts                   # needs an EVM API with `versions` in apis.json
```
Only the primary Worker gets a port. `wrangler dev` runs every `[build]` command in the primary's directory, so the secondary Workers use the `dev/*/wrangler.toml` copies without `[build]` and their prebuilt output. Delete `.dev-state` before a second run: the stub keeps balances.

## Debug
Logs: one JSON line per request with `domain: "gateway"`, api, version, account, status, code, credits, request id, latency. No payloads. `settle_failed` and `event_lost` lines mean the commit/release or the event did not go through.
