# Internal contracts (Phase 0 MVP)

How the Workers talk to each other. Public and dashboard endpoints are in [`console-api.md`](console-api.md); the request lifecycle and the AccountDO are in [`phase-0-technical-design.md`](phase-0-technical-design.md). Where those differ from ADR-015/016 (raw events, data placement), the ADRs win.

## 1. Workers, ports and bindings

| Worker | Package | Local port | Owns |
|---|---|---|---|
| `snapfzz-gateway-gateway` | `packages/gateway/workers/gateway` | 8787 | public API `/v1/...`, MCP proxying to domain Workers |
| `snapfzz-identity-auth` | `packages/identity/workers/auth` | 8788 | accounts, sessions, keys, OAuth |
| `snapfzz-billing-account` | `packages/billing/workers/account` | (Durable Object only) | exports Durable Object class `AccountDO` (ADR-028); no public route |
| `snapfzz-billing-billing` | `packages/billing/workers/billing` | 8789 | plans, checkout, webhooks, draws, benefits, pay links, top-ups; binds `AccountDO` by `script_name` |
| `snapfzz-usage-read` | `packages/usage/workers/read` | 8790 | dashboard usage reads |
| `snapfzz-usage-indexer` | `packages/usage/workers/indexer` | (queue consumer) | raw events → R2 + D1 aggregates |
| `snapfzz-feedback-feedback` | `packages/feedback/workers/feedback` | 8791 | `POST /v1/feedback/{token}`, dashboard reports |
| `snapfzz-agents-mcp` | `packages/agents/workers/mcp` | 8792 | MCP server, four tools (ADR-022) |
| `snapfzz-evm-chain` | `packages/evm/workers/chain` | 8793 | EVM engine (ADR-027) |
| `snapfzz-status-probe` | `packages/status/workers/probe` | 8794 | uptime probe (Durable Object alarm, once a minute) and `GET /v1/status` (ADR-030) |
| `snapfzz-security-security` | `packages/security/workers/security` | 8795 | security event ingest, bans, settings, ban snapshot, `/v1/admin/security/*` (ADR-033) |
| `snapfzz-jobs-jobs` | `packages/jobs/workers/jobs` | 8796 | queued APIs (`queue-r2`): submit, queue consumers (standard and priority), job status and results, uploads (§8.1) |
| `snapfzz-solana-chain` | `packages/solana/workers/chain` | 8797 | Solana engine (ADR-027) |
| `snapfzz-util-render` | `packages/util/workers/render` | 8798 | visual and document APIs (ADR-043); the gateway binds it as `UTIL` |
| web | `packages/web` | 3000 | site and dashboard |

Shared resources (same names in every `wrangler.toml` that needs them):
- D1 `CORE` = database `snapfzz-core`, id `00000000-0000-0000-0000-00000000c0re`. Each domain keeps its tables in its own `migrations/`, files named `NNNN_<domain>.sql` with ranges identity 0001–0099, billing 0100–0199, usage 0200–0299, feedback 0300–0399, agents 0400–0499, security 0600–0699. The dev script applies all of them in number order.
- D1 `STATUS` = database `snapfzz-status`, id `00000000-0000-0000-0000-0000000057a7`, only for `snapfzz-status-probe` (ADR-030). Migrations `0500`–`0599` in `packages/status/migrations`; `scripts/d1-databases.ts` sends them there instead of `snapfzz-core`.
- KV `KEYS` (id `snapfzz-keys`): `key:<hash>` → `KeyInfo` JSON `{account_id, key_id, mode, revoked, scopes?, daily_limit_credits?}`, written by identity, read by the gateway. `scopes` and `daily_limit_credits` are set only for OAuth access tokens (`agt_…`): the scopes the person granted and the daily limit converted to millicredits through the pricing credit price (`credit_reference_usd_cents`). An API key has neither and may use everything. Entries live 300 s (DEC-040); a revoked key or token is rewritten as a tombstone (`revoked: true`, 600 s) so that no Worker keeps accepting it. An OAuth entry without `scopes` is treated as stale and looked up again.
- KV `KEYS` also holds `security:snapshot`: the ban snapshot `{v, built_at, ips, fps, emails, email_domains, accounts, settings: {hard_ban, auto_watch}}`. Emails are stored as `hex(sha256("email:" + email))`, so the snapshot holds no address in clear. Domains are stored as they are, and a domain ban also covers its subdomains. Only `snapfzz-security-security` writes it, when an admin changes a ban or a setting. Every guarded Worker and the web app read it: cached 60 s per isolate, then served stale while one refresh runs. A cold isolate waits at most 300 ms, and any failure means no bans, so the guard fails open (ADR-033, MEM-029).
- Queue `snapfzz-raw-events`, producer binding `EVENTS` (gateway), consumer `snapfzz-usage-indexer`.
- R2 `RAW` = bucket `snapfzz-raw` (indexer only).
- Queues `snapfzz-jobs` and `snapfzz-jobs-priority` (producer bindings `JOBS`, `JOBS_PRIORITY`, consumer `snapfzz-jobs-jobs`) and R2 `RESULTS` = bucket `snapfzz-jobs` (prefixes `results/`, `uploads/`), all owned by the jobs Worker (§8.1).
- Durable Object namespace `ACCOUNTS`: class `AccountDO` in script `snapfzz-billing-account` (ADR-028). Object name `{account_id}:{mode}` (`live` | `test`), so test keys have their own balance.
- Service bindings: `AUTH` → identity, `BILLING` → billing, `FEEDBACK` → feedback, `GATEWAY` → gateway (MCP), `SECURITY` → `snapfzz-security-security` (gateway, MCP, identity, billing, usage read, status probe and web), `JOBS` → `snapfzz-jobs-jobs` (gateway), `BILLING` → billing (also jobs), `CHAIN_EVM` → `snapfzz-evm-chain` (later `CHAIN_SOLANA`, …, `UTIL`).
- Secrets (same value in every Worker that uses them, `.dev.vars` in dev): `INTERNAL_SECRET`, `SESSION_SECRET`, `KEY_PEPPER`, `FEEDBACK_SECRET`; billing also `POLAR_ACCESS_TOKEN`, `POLAR_WEBHOOK_SECRET`, `DEV_PAYMENTS=1` in dev. The security Worker also takes `SNAPFZZ_ADMIN_TOKEN` (admin routes) and `SECURITY_INGEST_SECRET`, which it shares with the web app so that the site can report events without holding `INTERNAL_SECRET`.

Every internal HTTP call is signed with `X-Snapfzz-Internal` (`snapfzz_shared_core::internal`, made by `snapfzz_shared_edge::call`) and checked with `require_internal`, `read_internal` or `read_internal_json`. The header is `<unix seconds>.<hex HMAC-SHA256(INTERNAL_SECRET, message)>` and the message is five lines: `ts`, `METHOD`, `path`, `query` (without `?`), `hex(sha256(body))`. The signature therefore covers the method, the path, the query and the body, and a call is accepted for 60 s. Every Worker must run the same version of this scheme: deploy them together (a mix of old and new refuses every internal call). Errors cross Workers in the FR-GW-5 JSON shape and are re-raised with `remote_error`. A response is passed through by the gateway only when it is a well-formed `ApiError` body from our own Worker; anything else becomes `upstream_unavailable`. The messages of `internal` and `upstream_unavailable` are generic on the wire; the detail is logged with the request id.

Environment: every Worker needs `ENVIRONMENT` set to `production`, `staging` or `dev`; a missing or unknown value fails closed (the request is refused). Dev behaviour (`dev_link`, the `/dev/*` payment routes) needs `ENVIRONMENT=dev` and an explicit `DEV_MODE=1`, which only `.dev.vars` carries; production tomls never do, and `scripts/deploy-guard.ts` refuses to deploy a Worker that has them. Billing dev payments also need `DEV_PAYMENTS=1`.

OAuth scopes and limits: the gateway refuses a call whose token lacks `apis` with `forbidden_scope` (403). The `usage` scope gates the `credits_remaining` header and fields, and `pay_links` gates `pay_url`. The daily limit is enforced in the AccountDO: credits charged today (UTC day) per connection plus credits held by calls in flight, plus the new call, must not exceed `daily_limit_credits`; otherwise `billing.daily_limit_reached` (429, `retry_after_s` to the next UTC day).

## 2. Identity (exists)
- `POST /internal/keys/lookup {hash}` → `KeyInfo`. The gateway first reads KV `key:<hash>`; `hash = snapfzz_identity_core::key_hash(KEY_PEPPER, key)`.
- `POST /internal/sessions/verify` with the dashboard's `Authorization: Bearer snapfzzs.…` → `{account}`. Every other Worker resolves dashboard sessions through this call.
- `POST /internal/principal` with the caller's bearer token (a session, or a CLI `snapfzzo_…` token with the `console` scope) → `{account, auth: {via: "session"} | {via: "cli", connection_id, scopes, expires_at}}`; `account.email_verified` is true for every account (each is created from a verified email; the free jackpot needs it). Usage, billing and feedback use it (ADR-036); a Worker that changes something sensitive for `via: "cli"` must consume an approval.
- `POST /internal/approvals/consume {account_id, grant_id, approval_id, action, payload}` → `{ok: true}`. Billing uses its own approvals (`billing.checkout|topup|cancel`) here; identity uses its own in-process. Errors keep the `identity.approval_*` codes.
- `GET /internal/accounts/{id}` → `{account, status}`.
- `POST /internal/tokens/lookup {hash}` → `KeyInfo` for an OAuth access token (`snapfzzo_…`, same `key_hash`). `key_id` is the agent connection id (`agt_…`), `mode` is always `live`. Unknown or expired: 401 `identity.invalid_token`. The gateway and the MCP Worker read KV `key:<hash>` first, as for API keys.
- `GET /internal/connections/{id}` → the connection (account, client, daily limit in USD cents, revoked).

## 3. Gateway → AccountDO (billing)
Called on the DO stub (`ACCOUNTS.idFromName("{account_id}:{mode}")`), JSON in and out:

| Call | Body | Answer |
|---|---|---|
| `POST /reserve` | `{request_id, api_id, api_version, key_id, list_credits}` | `{reservation_id, credits, remaining}` — `credits` is what this call will cost after benefits and free calls (may be 0). Errors: `insufficient_credits` (with `pay_url`, `credits_required`) when plan credits and top-ups do not cover the call (no overage, DEC-050), `rate_limited` (with `retry_after_s`), `forbidden_tier`. |
| `POST /commit` | `{reservation_id, status, latency_ms}` | `{credits, remaining}` |
| `POST /release` | `{reservation_id}` | `{remaining}` |
| `POST /grant` | `{delta, bucket, reason, ref, expires_at?, renew?}` | idempotent on `ref`. `bucket` is `monthly`, `bonus` or `prepaid`; `expires_at` (ms) makes a lot that expires; `renew` `{period_start, period_end, carry_until?}` starts a new credit period (leftover monthly credits are replaced, or carried until `carry_until`). The answer is `{duplicate, applied, remaining, rolled_over}`; nothing is owed for the period that closed. |
| `POST /settings` | `{plan_id, billing, status, period_start, period_end, rps, tiers_allowed, benefits, free_grants}` | pushed by billing on every purchase, renewal, benefit or draw change. Older bodies with `overage_allowed` and `cap_credits` are accepted and those fields ignored (DEC-050). |
| `GET /state` | — | balances by bucket, plan, cap, period |
| `POST /jackpot-spin` | `{key, channel, connection_id?, ip_hash, winner}` (billing only, `live` objects only) | `{spin, you, replayed}`: free jackpot spin (DEC-070, ADR-046). Ordered per account; idempotent on `key`; runs the D1 spin batch and grants the win as a bonus lot (`ref jackpot:{spin}`). Errors `jackpot.*`. |
| `GET /jackpot-state` | — | `{spins_left_today, next_spin_at, pending}`; settles spins left pending by a failure |

- Every amount in this contract (`list_credits`, `credits`, `remaining`, `delta`, `daily_limit_credits`, usage `credits`, raw event `credits_list`) is integer **millicredits** (ADR-029: 1 credit = 1000 mc). Only error bodies and headers that reach clients carry credit strings (`credits_required`, `credits_remaining`, `daily_limit_credits` in errors; `X-Credits-*`).
- `list_credits` = millicredits of the catalog version's `credit_tier` from `packages/pricing` (ADR-025: each major has its own tier).
- A call that fails (non-2xx from the domain Worker, timeout) is released: it never costs credits. Reservations not committed within 60 s are released by the DO alarm.
- Test mode: the DO for `{account}:test` is created with the `test_mode` grant from `plans.json` and only allows its `tiers_allowed`.

## 4. Gateway → domain Worker
`POST /internal/call` on `CHAIN_<X>` with `X-Snapfzz-Api-Id`, `X-Snapfzz-Api-Version` (the resolved major) and the caller's JSON body; answer is the output with `X-Api-Version` (see `snapfzz_shared_edge::serve`). The gateway picks the binding from `Matched::domain()`.

## 5. Gateway response and raw event
- Headers on every response: `X-Request-Id`, `X-Api-Version` (success), `X-Credits-Used`, `X-Credits-Remaining`, `X-Feedback-Url` (ADR-026), `Deprecation`/`Sunset` for deprecated versions. Errors also carry `error.feedback_url`.
- After commit or release, one `RawEvent` (`snapfzz_shared_core::event`) is sent to `EVENTS`. This is the only per-request write (ADR-015).

## 6. Feedback
- Token: `snapfzz_shared_core::feedback::sign(FEEDBACK_SECRET, claims)`, URL `{public origin}/v1/feedback/{token}`. The gateway forwards `/v1/feedback/*` to `FEEDBACK`.
- `POST /v1/feedback/{token} {kind: bug|wrong_result|docs|idea|other, message, expected?}` → `201 {id}`; once per `request_id`. No key needed. Rejects messages that contain key-like secrets (`feedback.secret_detected`, ADR-006).
- `GET /v1/feedback` (session) → the account's reports, newest first.

## 7. Usage
- Indexer: batches of `RawEvent` → R2 `raw/{yyyy}/{mm}/{dd}/{hh}/{batch}.ndjson` and upserts D1 `usage_minute(account_id, mode, api_id, api_version, key_id, minute, calls, ok, errors, credits)`.
- `minute` is Unix ms truncated to the minute. `credits` is the list price of 2xx calls and 0 otherwise, because `RawEvent` carries no charged amount. Table `usage_call(event_id PK, …)` makes the indexer idempotent: it inserts with `OR IGNORE`, then recomputes each touched `usage_minute` cell from `usage_call` (kept 1 year, DEC-066; slim log index with `method`, `path`, `error_code`, `channel`, `has_exchange`, ADR-031). The indexer also writes `{account_id}/{yyyy}/{mm}/{dd}/{request_id}.json` (kept 1 year by an R2 lifecycle rule, DEC-066) (redacted request and response) to R2.
- MCP invoke sets `X-Snapfzz-Channel: mcp` on the gateway call, signed with `X-Snapfzz-Internal`; the raw event channel is `mcp`.
- Read Worker serves `console-api.md` §5 from `usage_minute`, and `GET /v1/logs`, `GET /v1/logs/{request_id}` from `usage_call` and R2 (ADR-031).

## 8. Security (ADR-033)
- Every public Worker calls `snapfzz_security_edge::guard` before routing. The web middleware calls `guardRequest`. Billing's Polar webhook is the one exception.
- `POST /internal/security/events {events: [SecurityEvent]}` (at most 20) on `SECURITY`. It is signed with `X-Snapfzz-Internal` using `INTERNAL_SECRET` from Workers, or `SECURITY_INGEST_SECRET` from the web app. Rows are inserted with `ON CONFLICT(id) DO NOTHING`, so a retry is harmless, and events older than 90 days are deleted. The guard reports only the first refusal per address and signature in 60 s, and it reports after the response (`wait_until`).
- Account and email bans: identity refuses a banned email at magic-link and at session issue. The gateway and the MCP Worker refuse a banned account after the key lookup. All of these answer `security.banned` (403).
- `security.too_many_requests` (429, `retry_after_s`) replaces the old `rate_limited` answers that came from the Workers Rate Limiting binding (MEM-029).

## 8.1 Jobs (ADR-007, ADR-014)
APIs with runtime `queue-r2` and `(job)` in their endpoint are queued. D1 migrations `0700`–`0799` (`job`, `upload`).
- **Submit.** The gateway authenticates, resolves the version, and reserves credits with `hold_ms` = 2 h (the AccountDO caps a hold at 3 h; a synchronous call keeps 60 s). It then calls `POST /internal/jobs/submit` on `JOBS` with the signed body `snapfzz_jobs_core::model::Submit` (account, key, request id, the reservation request and reply, the `Idempotency-Key`, the input). The jobs Worker checks the input with the API's `validate` (shape and size limits) and that the named uploads exist, enforces one job per `Idempotency-Key` (the same input returns the same job; another input is `jobs.idempotency_conflict`) and at most 50 active jobs per account, writes the job to D1, queues it, and answers `202 {job_id, status: "queued", priority, poll}` with `X-Snapfzz-Credits-Mc`. Any non-2xx answer is released by the gateway like a failed sync call.
- **Credits.** The reply of `/reserve` also carries `free_ref` and `priority`. For an accepted job the gateway neither commits nor releases and sends no raw event. The jobs Worker commits (`status: 200`) when the job succeeds and releases when it fails, through billing's `POST /internal/do/{account}/{mode}/{commit|release}`, and sends the one raw event (status 200, or the error's status and code, so a failed job is not billed). A hold that expires first is released by the DO alarm, which under-charges rather than over-charges. A monthly free call (`free_ref` = `monthly:<benefit>:<period>`) covers a job only up to the benefit's `max_rows`; a bigger job releases it and reserves again with `no_free: true`, paying in credits. A draw's `free_jobs` grant (`merkle_1`) has no row limit.
- **Priority.** `priority` is true when the account's plan has `priority_queue` (MAX), the benefit `priority_queue` is picked, or a `priority_30d` trial is running. Those jobs go to `snapfzz-jobs-priority` at once; the others go to `snapfzz-jobs` after 3 s, and a standard job that finds a priority job waiting in D1 sends itself again 10 s later (Queues have no priorities, so this keeps the order without using retries).
- **Run.** One job per queue invocation. D1 is the truth: `claim` moves `queued` (or a `running` job with no heartbeat for 20 min) to `running`, so a redelivery never runs a job twice at once. A retryable error (a node did not answer) is tried again after 15 to 60 s, up to 3 attempts, then `jobs.attempts_exhausted`. Results go to R2 `results/{account}/{job}.{ext}` as a multipart object, so a result can be much larger than the Worker's memory. They are kept 7 days (R2 lifecycle rule and `expires_at`).
- **Public endpoints** (gateway, key required, no credits, no raw event): `GET /v1/jobs`, `GET /v1/jobs/{id}` (`queued | running | succeeded | failed | cancelled`, progress, summary, result link), `GET /v1/jobs/{id}/result` (streams the file), `POST /v1/jobs/{id}/cancel` (queued only), `POST /v1/uploads` (raw body with `Content-Length`, at most 64 MB, streamed to R2, returns `upload_id`; kept 24 h). Internally they are `POST /internal/jobs/{list,get,cancel,result}` with the account in the signed body, and `PUT /internal/uploads?account=&mode=` signed over method, path and query (the body is streamed, not buffered).
- **Node access.** `evm.logs.export` reads `RPC_<NETWORK>` secrets of the jobs Worker, like a domain Worker (provider-agnostic, DEC-004).

## 9. Changes
- 2026-12-06: `snapfzz-jobs-jobs` (port 8796), queues `snapfzz-jobs` and `snapfzz-jobs-priority`, R2 `snapfzz-jobs`, migrations 0700–0799, the `JOBS` binding, `hold_ms` and `no_free` on `/reserve`, `free_ref` and `priority` in its reply (§8.1).
- 2026-12-06: `snapfzz-security-security` (port 8795), migrations 0600–0699, KV `security:snapshot`, the `SECURITY` binding and `SECURITY_INGEST_SECRET` (ADR-033). The `[[ratelimits]]` bindings are removed.
- 2026-12-05: `snapfzz-status-probe` (port 8794) and its own D1 `snapfzz-status` (ADR-030). It calls no other Worker: it checks the public URLs as a customer would.
- 2026-12-05: billing's `POST /internal/billing/run-periods` became `POST /internal/tasks/{task_id}` (plus `GET /internal/tasks`); the one cron trigger runs tasks by id (DEC-035).
- 2026-12-05: billing Worker added `expires_at` and `renew` to `/grant`, the settings shape above, and `POST /internal/do/{account}/{live|test}/{call}` (signed) which forwards any call of §3 to the DO. Billing also serves `GET /v1/billing/ledger` and `/invoices` (signed in).- 2026-12-05: first version, for the MVP agents.
