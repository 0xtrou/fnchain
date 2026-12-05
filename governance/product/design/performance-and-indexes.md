# Performance and indexes

Living document. Review of the backend's D1 indexes, hot path, and architecture against the ADRs. Written 2026-12-05 on `claude/gifted-goldberg-4y7db7` plus the changes listed here.

Production runs on Cloudflare Workers Free (10 ms CPU per request). Numbers below are from the Cloudflare docs read on 2026-12-05 unless marked "estimate".

## 1. How the index check works

`bun scripts/check-sql-plans.ts` (`bun run sql:check`, a step of `bun run gate`, 0.1 s):

1. Applies every `packages/*/migrations/*.sql` to an in-memory SQLite in the order `scripts/dev.ts` and `scripts/deploy.ts` use (by number, then name).
2. Reads every Rust source under `packages/` (not tests, not `#[cfg(test)]` modules), finds each string literal that starts with `SELECT`, `INSERT`, `UPDATE`, `DELETE` or `CREATE`, joins `\` continuations and fills in `const` and `format!` fragments. A statement built any other way (placeholders it cannot resolve) fails the check, so new SQL cannot hide from it.
3. Runs `EXPLAIN QUERY PLAN` on each statement. An `ON CONFLICT` target without a unique index fails here, because SQLite refuses to prepare it.
4. Fails on a full scan, a temp B-tree, a correlated subquery or a leading-wildcard `LIKE`, unless the statement is in `ALLOW` with a written reason.
5. Fails when a hot statement's plan is not the expected one (`EXPECT`). This catches an index used for only part of the WHERE (this is how the usage recompute scanned an account's whole history while still showing `SEARCH`).
6. Fails on a redundant index (a prefix of another on the same table) and on a foreign key column that no index starts with (`FK_ALLOW` lists three, with the reason).
7. The AccountDO's own SQLite is checked against the `CREATE` statements in `do_account.rs`.

`scripts/check-sql-plans.test.ts` proves the checker catches each of these. `--report` prints the inventory below; `SQL_CHECK_ROOT=<dir>` plus `--report` reproduces the "before" plans from an older checkout.

Applying the migrations in real workerd with `wrangler d1 execute --local` (what `dev:stack` does per file) also works for all 11 files. The full `bun run dev:stack` (which builds every Worker with `worker-build`) was not run here.

## 2. Index changes

New migrations only; old ones are untouched. Numbers follow each domain's range.

| Migration | Change | Why |
|---|---|---|
| `identity/0005_indexes.sql` | add `session_expires`, `magic_link_expires`, `oauth_code_expires`, `oauth_token_refresh_expires` | Lookup path for the expiry cleanup of tables that grow on every sign-in or token refresh. No other query uses them. |
| `billing/0101_indexes.sql` | `billing_order_account_time(account_id, created_at, id)` replaces `billing_order_account` | The list orders by `created_at DESC, id DESC`; without `id` in the index every call sorted the account's rows. The old index is a prefix of the new one, so it is dropped. |
| | `invoice_account_time(account_id, created_at, id)` replaces `invoice_account` | Same. |
| | `draw_account_time(account_id, created_at, id)` replaces `draw_account`; new partial `draw_unapplied(account_id, created_at, id) WHERE applied = 0` | Same, and the effect-retry sweep reads only unapplied draws instead of all of an account's draws. |
| | `credit_ledger_account_id(account_id, id)` replaces `credit_ledger_account_time` | The only ledger read is `ORDER BY id DESC LIMIT n`. Nothing reads by `created_at`, so that index only cost writes. |
| | `admin_outbox_pending(next_attempt_at, created_at) WHERE delivered_at IS NULL` replaces `admin_outbox_due`; partial `admin_outbox_delivered(delivered_at) WHERE delivered_at IS NOT NULL` | The flush read `delivered_at IS NULL ... ORDER BY created_at` and sorted. The partial index holds only the undelivered rows (the table's growing part is the delivered rows). The second index serves cleanup. |
| | partial `webhook_event_provider_received(received_at) WHERE provider <> 'internal'` | Cleanup of provider webhook ids. Rows with provider `internal` are once-only guards and are never deleted, so they stay out of the index. |
| `usage/0201_indexes.sql` | `usage_call_recent(account_id, mode, ts, event_id)` replaces `usage_call_account` | Recent calls sorted the account's 7 days of rows to take 50. Now it reads 50 index entries. The recompute below also needs the `ts` range. |
| | covering `usage_minute_window(account_id, mode, minute, api_id, key_id, calls, errors, credits)` replaces `usage_minute_account` | The three dashboard aggregates read the time window from the index alone, with no lookup into the table. Same number of written rows as before (one index). |
| `feedback/0301_indexes.sql` | `feedback_account_time(account_id, created_at, id)` replaces `feedback_account`; add `feedback_time(created_at, id)` | Account list sorted on `id`; the all-accounts list scanned the table. |
| AccountDO `init()` | `CREATE INDEX IF NOT EXISTS reservation_expires` | `expires_at <= ?` and `MIN(expires_at)` scanned the reservation table on every alarm. Existing objects get the index on next wake. |

Kept on purpose (no query reads them today): `feedback_api` (a by-API admin view is plausible, volume is low) and `billing_order_provider` (a unique constraint, not a lookup).

### Write cost

On D1 an index adds one written row for each write that touches an indexed column, and Free allows 100,000 rows written per day. Indexes per table after this change (a primary key or unique constraint counts):

| Table | Indexes | Note |
|---|---|---|
| `usage_call` | 3 | one row plus 3 index rows per API call (4 rows written). `usage_call_ts` is only for the 7-day prune. |
| `usage_minute` | 2 | one upsert per touched minute and account per queue batch |
| `credit_ledger` | 2 | one upsert per account, mode and active hour |
| `session`, `magic_link`, `oauth_token` | 2, 3, 5 | one row per sign-in or refresh; each expiry index adds one written row |
| `webhook_event` | 2 | one per provider event |
| `draw`, `admin_outbox`, `feedback` | 3, 3, 5 | low volume |

## 3. Retention and cleanup

The cron is the single task registry in `packages/billing/core/src/tasks.rs` (DEC-035). Two daily tasks were added; every delete is batched (500 rows, through an expiry index) and bounded so one run stays under the 50 queries a Workers Free invocation may run (the Paid limit is 1,000; MEM-005 lists only the Paid figure).

| Table | Retention | Cleanup | Status |
|---|---|---|---|
| `session` | expiry + 7 days | `identity.cleanup`: billing's cron calls auth `POST /internal/cleanup` (signed) | added |
| `magic_link` | expiry + 1 day | same | added |
| `oauth_code` | expiry + 1 day | same | added |
| `oauth_token` | refresh expiry + 7 days (a rotated token is still recognised until its refresh expiry) | same | added |
| `passkey_challenge`, `social_state` | expiry + 1 hour | same task, plus the existing delete at the start of each sign-in, now limited to 100 rows | added / bounded |
| `webhook_event` (provider ids) | 30 days | `billing.cleanup` | added |
| `webhook_event` (`internal` guards) | forever | none: deleting a `slots:`, `discount:`, `upgrade:`, `pulls:` or `lapse:` guard would let a retried step apply twice. A few rows per account and period. | documented |
| `admin_outbox` | delivered + 7 days | `billing.cleanup` | added |
| `usage_call` | 7 days | indexer `PRUNE`, every batch (existing) | existing |
| `usage_minute` | 100 days (dashboard max is 90) | indexer deletes up to 200 old minutes of each account it indexes, every batch | added. An account that stops calling keeps its rows. |
| raw events in R2 | forever | none. NDJSON, one object per batch, keyed by event ids. Add an R2 lifecycle rule when a retention is decided. | recommended |
| `credit_ledger` | forever | none: a financial record | documented |
| `benefit_trial`, `free_grant`, `draw`, `invoice`, `billing_order` | forever | none: their ids are idempotency keys or records | documented |
| `oauth_client` (DCR) | forever | none. Registration is rate limited per day, so growth is bounded; deleting clients with no grant needs an index on `agent_grant(client_id)`. | recommended |
| `feedback` | forever | none, low volume | documented |
| AccountDO `usage_hour` | 48 h after flush (existing); `grant_ref` grows one row per grant | none for `grant_ref`, which is tiny | documented |

Production caveat (MEM-018): Workers Free allows 5 cron triggers per account and the account uses them all, so the billing cron does not deploy there today. Until it does, the two daily cleanups and `billing.periods` do not run in production. Only the bounded deletes in the sign-in paths and the indexer prune still run.

## 4. Hot path of one API call

Gateway, key in KV, domain Worker answers 2xx:

| Step | Subrequests / storage ops |
|---|---|
| KV get `key:<hash>` | 1 KV read |
| AccountDO `/reserve` | 1 DO fetch; SQL: 2 reads (account, reservation), 2 writes (reservation, account json); `get_alarm`, and `set_alarm` when none or later |
| Domain Worker `/internal/call` | 1 service fetch (+1 node RPC fetch for chain-reading APIs) |
| After the response (`wait_until`): DO `/commit` | 1 DO fetch; SQL: 2 reads, 3 writes (delete reservation, `usage_hour` upsert, account json) |
| After the response: queue `send` | 1 queue write |
| Indexer, per batch of up to 100 | 1 R2 put, 1 D1 batch: per event 1 insert (4 rows written), per touched minute 1 recompute and 1 upsert, 1 prune |

Gateway total: 5 subrequests (Free allows 50). A key cache miss adds 1 subrequest to the gateway and, inside auth, a D1 read, a KV put and a D1 write, at most once per key per 5 minutes.

CPU per call is small: key HMAC, three internal HMACs, one feedback-URL HMAC, JSON. Catalog (52 KB) and pricing are parsed once per isolate (`OnceLock`), not per request.

Release builds of the 8 Workers, before `wasm-opt` (raw / gzip): gateway 2.2 MB / 0.51 MB, identity 2.4 / 0.61, billing 3.0 / 0.68, evm-chain 3.0 / 0.70, mcp 1.9 / 0.47, feedback 1.7 / 0.43, usage-read 1.6 / 0.41, indexer 1.4 / 0.31. All are far under the 3 MB compressed Free limit. Cold start was not measured here (no workerd run of the wasm).

### Crypto CPU (measured natively, wasm is an estimate)

Native release build, opt-level 3, this machine: RSA-2048 PKCS#1 v1.5 verify 0.19 ms (building the public key from `n` and `e` adds 0.01 ms), P-256 ECDSA verify 0.31 ms, P-256 sign 0.23 ms. The Workers are built with `opt-level = "z"` for wasm, where big-integer code is typically several times slower, so estimate 1 to 3 ms for a passkey check and for the Apple client-secret signature, and 1 to 2 ms for a Google or Apple RS256 id-token check. That leaves a margin under 10 ms for each, but a social sign-in does JWKS parse, id-token parse and verify, a session insert and several D1 calls in one request, so it is the nearest to the limit. Measure it in workerd before launch (F-P5).

## 5. Findings

Severity: High = wrong result or outage risk; Medium = cost or latency that grows with use; Low = tidy. Status: fixed, or recommended.

### Performance

| ID | Severity | Finding | Status |
|---|---|---|---|
| F-P1 | High | `usage_call` recompute (`RECOMPUTE`) filtered on `minute = ?`, but the index is on `ts`, so each touched minute read the account's whole 7 days of calls. A batch with k minutes cost k times the account history. The plan still said `SEARCH`. | fixed: `ts >= ?3 AND ts < ?3 + 60000` added (same rows), and `EXPECT` pins the plan |
| F-P2 | High | `due_subscriptions` returned every subscription with `period_end <= now`, oldest first, limit 200. Lapsed and canceled rows keep their `period_end` for good, so after 200 of them the yearly-plan month roll never reached newer rows, and each run did 200 `once` writes for nothing. | fixed: only rows the job can act on (yearly roll due, or canceled or past grace without a `lapse:` guard). A scan of historical lapsed rows by `subscription_period` remains; a `lapsed_at` column would remove it (F-P9). |
| F-P3 | Medium | Recent calls, order, invoice, draw, ledger and feedback lists sorted in a temp B-tree on every call. | fixed (indexes) |
| F-P4 | Medium | Dashboard aggregates read `usage_minute` rows with a lookup per index entry, three queries one after another. `usage_minute` was never pruned. | fixed: covering index, the three run concurrently (`try_join!`), 100-day retention |
| F-P5 | Medium | Crypto CPU in sign-in and passkeys is estimated, not measured in wasm (section 4). `opt-level = "z"` slows it. | recommended: measure in workerd; if over 5 ms, set `[profile.release.package.p256]`, `rsa`, `crypto-bigint`, `num-bigint-dig` to `opt-level = 3` (wasm gets larger, there is room) |
| F-P6 | Medium | Free-plan ceilings, from the docs: Queues 10,000 operations per day, 3 per message, so about 3,300 API calls per day. D1 100,000 rows written per day, 4 to 6 per call, so about 16,000 to 25,000 calls. KV 1,000 writes per day: the key cache is rewritten every 5 minutes per active key (288 per key per day). DO SQLite writes about 5 rows per call. D1 allows 50 queries per invocation on Free. | recommended: these are plan limits, not code bugs; the queue is the first to hit. Raising `KEY_CACHE_TTL_S` is a security trade (suspended accounts keep working longer), so it is a founder decision. |
| F-P7 | Medium | Invalid keys are not cached. Every request with an unknown key goes gateway to auth to D1. | recommended: KV negative entry for 60 s (KV's minimum), in the gateway auth path (another agent's area) |
| F-P8 | Low | AccountDO writes the whole account JSON on every reserve and commit and reads it again, 4 to 5 row operations per call. Holding the account in memory and writing behind would cut that to about 2, at the cost of a correctness review. | recommended |
| F-P9 | Low | `run_periods` handles up to 200 subscriptions, at about 8 queries each: over the Free 50-query limit when many are due. | recommended: batch of 5 on Free, or a `lapsed_at` column so finished rows leave the index |
| F-P10 | Low | Each queue batch is one D1 batch of up to about 300 statements. Multi-row `INSERT ... VALUES` (8 rows per statement stays under 100 bound parameters) would cut it about 8 times. | recommended |
| F-P11 | Low | `odoo::flush` sends up to 20 events one after another, after every billing request when Odoo is configured, with no timeout on `edge::https`. | recommended: send only when this request queued an event; add a fetch timeout |
| F-P12 | Low | `engine()` is rebuilt on each request in `snapfzz-evm-chain`. It is string checks and boxes, tens of microseconds; schemas are lazy. The AccountDO parses the whole catalog once per DO isolate to look up a tier. | recommended: cache in a `thread_local`; look the tier up from a small map |
| F-P13 | Low | `connections.rs` used `LIKE 'agt\_%' ESCAPE` without `mode`, which cannot use an index range. | fixed: `mode = 'live'` and a key range |
| F-P14 | Low | The delete of expired `social_state` and `passkey_challenge` rows at each sign-in start was unbounded. | fixed: 100 rows per call |

### Architecture

| ID | Severity | Finding | Status |
|---|---|---|---|
| F-A1 | High | AccountDO is exported by the billing Worker (`script_name = snapfzz-billing-billing`), so a bad billing deploy or a billing outage takes down every API call (reserve fails). Webhooks, checkout, Odoo and cron share the Worker with the lease. | recommended: move `AccountDO` into its own small Worker that only holds the class |
| F-A2 | High | The cron cannot deploy on Workers Free (MEM-018), so `billing.periods` (yearly month roll, lapses) and the cleanups do not run in production. | recommended: founder decision, section 6 |
| F-A3 | Medium | The usage queue consumer has `max_retries = 5` and no dead letter queue. A batch that fails five times is dropped, and those calls are never counted. The raw events are in R2 only if `archive` ran before the failure (it runs first, so usually yes). | recommended: add `dead_letter_queue` and a replay path from R2 |
| F-A4 | Medium | Polar webhook handling checks `seen_event`, processes, then `record_event`. Two concurrent deliveries of one id both process. The effects are idempotent (ledger `ref`, `once` guards, `INSERT OR IGNORE`), so the result is right, but the guard is not atomic. | recommended (billing webhooks are being edited by another agent): claim the id first with `INSERT OR IGNORE` and release it on failure |
| F-A5 | Medium | Outbound `edge::https` (nodes, Polar, Resend, JWKS, Odoo) has no timeout. The gateway caps a domain Worker call at 30 s (`UPSTREAM_TIMEOUT_MS`), and a failed call releases its reservation, but other callers can hang. | recommended: timeout inside `edge::https` |
| F-A6 | Medium | One D1 database (`snapfzz-core`) serves every domain; D1 runs one query at a time per database. The indexer's large batches and key lookups share that queue. Free also caps the database at 500 MB (Paid 10 GB). | recommended: watch `usage_call` size (7 days of rows); split usage into its own database when write volume grows. ADR-016 accepts the single database for now. |
| F-A7 | Low | Domain boundaries: no domain writes another's tables. Two cross-domain reads: billing reads `api_key` (`store.rs`, dashboard state) and identity reads `usage_minute` (`connections.rs`, daily limit). Both are SELECTs; neither blocks a deploy. | documented; replace with an internal call if a table moves |
| F-A8 | Low | ADR-027: every API is built with `Api::builder` and served through `serve`; only `evm` has a domain Worker so far. No hand-written dispatch found. ADR-020: no new error code was needed, the new route uses `INTERNAL_ONLY`. | checked |
| F-A9 | Low | Resilience if a Worker is down: auth down, cached keys work for up to 5 minutes, then calls fail; D1 down, calls with a cached key and a lease still work and credit flush retries by alarm; queue down, events are logged as `event_lost` and the call is under-charged (FR-CR-2); a domain Worker down, the call fails and costs nothing; indexer down, the queue keeps messages 14 days. | documented |
| F-A10 | Low | Idempotency checked: reserve with the same request id returns the same reservation; grant is guarded by `grant_ref`; the ledger by `(account_id, ref)`; the indexer by `event_id` and a recompute instead of an add; the R2 key by batch hash. | checked |

## 6. Decisions the founder needs to make

1. **Cron on Workers Free.** Either move to Workers Paid, or free one of the 5 cron slots on the Cloudflare account. Until then `billing.periods` and both cleanup tasks do not run in production (F-A2).
2. **Key cache TTL** (`KEY_CACHE_TTL_S`, 300 s). A longer TTL saves KV writes (1,000 per day on Free) but delays when a suspended account stops working (F-P6).
3. **AccountDO in its own Worker** (F-A1): a deploy-structure change that needs a new ADR.
4. **Raw event retention in R2**: how long to keep the NDJSON archive.

## 7. Query inventory

Every SQL statement in the Rust sources, 138 in all. Frequency is the path that runs it. "Plan before" is the plan with the migrations and SQL text of the starting commit (`bd0ddb2`); `(same)` means unchanged. `insert, no read` means a plain insert (cost is the index count in section 2). Regenerate with `bun scripts/check-sql-plans.ts --report`; `bun run sql:check` fails when any of these regresses.

| # | Statement | Location | Frequency | Plan before | Plan after |
|---|---|---|---|---|---|
| 1 | `DELETE FROM social_state WHERE hash IN (SELECT hash FROM social_state WHERE expires_at < ?1 L...` | identity/auth/social.rs:128 | per sign-in | SEARCH social_state social_state_expires (expires_at<?) | SEARCH social_state COVERING social_state pk/unique (hash=?); LIST SUBQUERY 1; SEARCH social_state social_state_expires (expires_at<?) |
| 2 | `INSERT INTO social_state (hash, provider, verifier, nonce, next, created_at, expires_at) VALU...` | identity/auth/social.rs:134 | per sign-in | (same) | insert, no read |
| 3 | `SELECT provider, verifier, nonce, next, expires_at, used_at FROM social_state WHERE hash = ?1` | identity/auth/social.rs:184 | per sign-in | (same) | SEARCH social_state social_state pk/unique (hash=?) |
| 4 | `UPDATE social_state SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL` | identity/auth/social.rs:194 | per sign-in | (same) | SEARCH social_state social_state pk/unique (hash=?) |
| 5 | `INSERT INTO magic_link (hash, email, next, created_at, expires_at, new_account) VALUES (?1, ?...` | identity/auth/social.rs:259 | per sign-in | (same) | insert, no read |
| 6 | `SELECT account_id FROM social_identity WHERE provider = ?1 AND subject = ?2` | identity/auth/social.rs:288 | per sign-in | (same) | SEARCH social_identity social_identity pk/unique (provider=? AND subject=?) |
| 7 | `SELECT id, email, name, status, created_at FROM account WHERE id = ?1` | identity/auth/social.rs:295 | per sign-in | (same) | SEARCH account account pk/unique (id=?) |
| 8 | `UPDATE social_identity SET last_login_at = ?3 WHERE provider = ?1 AND subject = ?2` | identity/auth/social.rs:302 | per sign-in | (same) | SEARCH social_identity social_identity pk/unique (provider=? AND subject=?) |
| 9 | `INSERT INTO social_identity (provider, subject, account_id, email, created_at, last_login_at)...` | identity/auth/social.rs:312 | per sign-in | (same) | insert, no read |
| 10 | `SELECT id, account_id, name, prefix, mode, created_at, last_used_at, revoked_at FROM api_key ...` | identity/auth/keys.rs:71 | console, per user action | (same) | SEARCH api_key api_key_account (account_id=?) |
| 11 | `INSERT INTO api_key (id, account_id, name, prefix, hash, mode, created_at) VALUES (?1, ?2, ?3...` | identity/auth/keys.rs:96 | console, per user action | (same) | insert, no read |
| 12 | `SELECT COUNT(*) AS n FROM api_key WHERE account_id = ?1 AND revoked_at IS NULL` | identity/auth/keys.rs:139 | console, per user action | (same) | SEARCH api_key api_key_account (account_id=?) |
| 13 | `SELECT id, account_id, name, prefix, mode, created_at, last_used_at, revoked_at FROM api_key ...` | identity/auth/keys.rs:153 | console, per user action | (same) | SEARCH api_key api_key pk/unique (id=?) |
| 14 | `SELECT hash FROM api_key WHERE id = ?1` | identity/auth/keys.rs:168 | console, per user action | (same) | SEARCH api_key api_key pk/unique (id=?) |
| 15 | `UPDATE api_key SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL` | identity/auth/keys.rs:174 | console, per user action | (same) | SEARCH api_key api_key pk/unique (id=?) |
| 16 | `SELECT k.id, k.account_id, k.mode, k.revoked_at, a.status FROM api_key k JOIN account a ON a....` | identity/auth/keys.rs:240 | console, per user action | (same) | SEARCH k api_key pk/unique (hash=?); SEARCH a account pk/unique (id=?) |
| 17 | `UPDATE api_key SET last_used_at = ?2 WHERE id = ?1` | identity/auth/keys.rs:255 | gateway KV miss (once per key per 5 min) | (same) | SEARCH api_key api_key pk/unique (id=?) |
| 18 | `SELECT a.id, a.email, a.name, a.status, a.created_at FROM session s JOIN account a ON a.id = ...` | identity/auth/lib.rs:53 | every dashboard request (session check) | (same) | SEARCH s session pk/unique (id=?); SEARCH a account pk/unique (id=?) |
| 19 | `SELECT id, email, name, status, created_at FROM account WHERE id = ?1` | identity/auth/lib.rs:193 | internal, per request | (same) | SEARCH account account pk/unique (id=?) |
| 20 | `DELETE FROM session WHERE id IN (SELECT id FROM session WHERE expires_at < ?1 LIMIT 500)` | identity/auth/cleanup.rs:25 | daily cron task (DEC-035) | new statement | SEARCH session COVERING session pk/unique (id=?); LIST SUBQUERY 1; SEARCH session session_expires (expires_at<?) |
| 21 | `DELETE FROM magic_link WHERE hash IN (SELECT hash FROM magic_link WHERE expires_at < ?1 LIMIT...` | identity/auth/cleanup.rs:30 | daily cron task (DEC-035) | new statement | SEARCH magic_link COVERING magic_link pk/unique (hash=?); LIST SUBQUERY 1; SEARCH magic_link magic_link_expires (expires_at<?) |
| 22 | `DELETE FROM oauth_code WHERE hash IN (SELECT hash FROM oauth_code WHERE expires_at < ?1 LIMIT...` | identity/auth/cleanup.rs:35 | daily cron task (DEC-035) | new statement | SEARCH oauth_code COVERING oauth_code pk/unique (hash=?); LIST SUBQUERY 1; SEARCH oauth_code oauth_code_expires (expires_at<?) |
| 23 | `DELETE FROM oauth_token WHERE id IN (SELECT id FROM oauth_token WHERE refresh_expires_at < ?1...` | identity/auth/cleanup.rs:40 | daily cron task (DEC-035) | new statement | SEARCH oauth_token COVERING oauth_token pk/unique (id=?); LIST SUBQUERY 1; SEARCH oauth_token oauth_token_refresh_expires (refresh_expires_at<?) |
| 24 | `DELETE FROM passkey_challenge WHERE challenge IN (SELECT challenge FROM passkey_challenge WHE...` | identity/auth/cleanup.rs:45 | daily cron task (DEC-035) | new statement | SEARCH passkey_challenge COVERING passkey_challenge pk/unique (challenge=?); LIST SUBQUERY 1; SEARCH passkey_challenge passkey_challenge_expires (expires_at<?) |
| 25 | `DELETE FROM social_state WHERE hash IN (SELECT hash FROM social_state WHERE expires_at < ?1 L...` | identity/auth/cleanup.rs:50 | daily cron task (DEC-035) | new statement | SEARCH social_state COVERING social_state pk/unique (hash=?); LIST SUBQUERY 1; SEARCH social_state social_state_expires (expires_at<?) |
| 26 | `SELECT id, kind, name, redirect_uris, fetched_at FROM oauth_client WHERE id = ?1` | identity/auth/oauth.rs:89 | per OAuth authorize / registration | (same) | SEARCH oauth_client oauth_client pk/unique (id=?) |
| 27 | `INSERT INTO oauth_client (id, kind, name, redirect_uris, created_at, fetched_at) VALUES (?1, ...` | identity/auth/oauth.rs:116 | per OAuth authorize / registration | (same) | insert, no read |
| 28 | `SELECT COUNT(*) AS n FROM oauth_client WHERE kind = 'dcr' AND created_at > ?1` | identity/auth/oauth.rs:168 | per OAuth authorize / registration | (same) | SEARCH oauth_client COVERING oauth_client_created (kind=? AND created_at>?) |
| 29 | `INSERT INTO oauth_client (id, kind, name, redirect_uris, created_at, fetched_at) VALUES (?1, ...` | identity/auth/oauth.rs:179 | per OAuth authorize / registration | (same) | insert, no read |
| 30 | `INSERT INTO oauth_code (hash, grant_id, client_id, redirect_uri, scopes, code_challenge, crea...` | identity/auth/oauth.rs:317 | per OAuth authorize / registration | (same) | insert, no read |
| 31 | `SELECT id FROM agent_grant WHERE account_id = ?1 AND client_id = ?2 AND revoked_at IS NULL` | identity/auth/oauth.rs:356 | per OAuth authorize / registration | (same) | SEARCH agent_grant agent_grant_active (account_id=? AND client_id=?) |
| 32 | `UPDATE agent_grant SET scopes = ?2, daily_limit_usd_cents = ?3, client_name = ?4 WHERE id = ?1` | identity/auth/oauth.rs:363 | per OAuth authorize / registration | (same) | SEARCH agent_grant agent_grant pk/unique (id=?) |
| 33 | `INSERT INTO agent_grant (id, account_id, client_id, client_name, scopes, daily_limit_usd_cent...` | identity/auth/oauth.rs:372 | per OAuth authorize / registration | (same) | insert, no read |
| 34 | `SELECT key_id, SUM(credits) AS credits FROM usage_minute WHERE account_id = ?1 AND mode = 'li...` | identity/auth/connections.rs:57 | dashboard (connections page) | SEARCH usage_minute USING PRIMARY KEY (account_id=?); USE TEMP B-TREE FOR GROUP BY | SEARCH usage_minute COVERING usage_minute_window (account_id=? AND mode=? AND minute>?); USE TEMP B-TREE FOR GROUP BY |
| 35 | `SELECT id, account_id, client_id, client_name, scopes, daily_limit_usd_cents, created_at, las...` | identity/auth/connections.rs:70 | dashboard (connections page) | (same) | SEARCH agent_grant agent_grant pk/unique (id=?) |
| 36 | `SELECT id, account_id, client_id, client_name, scopes, daily_limit_usd_cents, created_at, las...` | identity/auth/connections.rs:81 | dashboard (connections page) | (same) | SEARCH agent_grant agent_grant_account (account_id=?) |
| 37 | `UPDATE agent_grant SET daily_limit_usd_cents = ?2 WHERE id = ?1` | identity/auth/connections.rs:113 | dashboard (connections page) | (same) | SEARCH agent_grant agent_grant pk/unique (id=?) |
| 38 | `UPDATE agent_grant SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL` | identity/auth/connections.rs:131 | dashboard (connections page) | (same) | SEARCH agent_grant agent_grant pk/unique (id=?) |
| 39 | `UPDATE oauth_token SET revoked_at = ?2 WHERE grant_id = ?1 AND revoked_at IS NULL` | identity/auth/connections.rs:137 | dashboard (connections page) | (same) | SEARCH oauth_token oauth_token_grant (grant_id=?) |
| 40 | `SELECT access_hash FROM oauth_token WHERE grant_id = ?1 AND access_expires_at > ?2` | identity/auth/connections.rs:147 | dashboard (connections page) | (same) | SEARCH oauth_token oauth_token_grant (grant_id=?) |
| 41 | `SELECT id, account_id, client_id, client_name, scopes, daily_limit_usd_cents, created_at, las...` | identity/auth/connections.rs:165 | dashboard (connections page) | (same) | SEARCH agent_grant agent_grant pk/unique (id=?) |
| 42 | `SELECT COUNT(*) AS n FROM magic_link WHERE email = ?1 AND created_at > ?2` | identity/auth/signin.rs:44 | per sign-in | (same) | SEARCH magic_link COVERING magic_link_email (email=? AND created_at>?) |
| 43 | `INSERT INTO magic_link (hash, email, next, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)` | identity/auth/signin.rs:55 | per sign-in | (same) | insert, no read |
| 44 | `SELECT id, email, name, status, created_at FROM account WHERE email = ?1` | identity/auth/signin.rs:105 | per sign-in | (same) | SEARCH account account pk/unique (email=?) |
| 45 | `INSERT INTO account (id, email, created_at) VALUES (?1, ?2, ?3) ON CONFLICT(email) DO NOTHING` | identity/auth/signin.rs:113 | per sign-in | (same) | insert, no read |
| 46 | `SELECT email, new_account, expires_at, used_at FROM magic_link WHERE hash = ?1` | identity/auth/signin.rs:130 | per sign-in | (same) | SEARCH magic_link magic_link pk/unique (hash=?) |
| 47 | `UPDATE magic_link SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL` | identity/auth/signin.rs:141 | per sign-in | (same) | SEARCH magic_link magic_link pk/unique (hash=?) |
| 48 | `INSERT INTO session (id, account_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)` | identity/auth/signin.rs:173 | per sign-in | (same) | insert, no read |
| 49 | `UPDATE session SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL` | identity/auth/signin.rs:199 | per sign-in | (same) | SEARCH session session pk/unique (id=?) |
| 50 | `INSERT INTO oauth_token (id, grant_id, access_hash, refresh_hash, scopes, access_expires_at, ...` | identity/auth/token.rs:63 | per OAuth exchange / refresh | (same) | insert, no read |
| 51 | `SELECT g.client_id, g.revoked_at, a.status FROM agent_grant g JOIN account a ON a.id = g.acco...` | identity/auth/token.rs:93 | per OAuth exchange / refresh | (same) | SEARCH g agent_grant pk/unique (id=?); SEARCH a account pk/unique (id=?) |
| 52 | `SELECT grant_id, client_id, redirect_uri, scopes, code_challenge, expires_at, used_at FROM oa...` | identity/auth/token.rs:142 | per OAuth exchange / refresh | (same) | SEARCH oauth_code oauth_code pk/unique (hash=?) |
| 53 | `UPDATE oauth_code SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL` | identity/auth/token.rs:153 | per OAuth exchange / refresh | (same) | SEARCH oauth_code oauth_code pk/unique (hash=?) |
| 54 | `SELECT id, grant_id, scopes, refresh_expires_at, rotated_at, revoked_at FROM oauth_token WHER...` | identity/auth/token.rs:190 | per OAuth exchange / refresh | (same) | SEARCH oauth_token oauth_token pk/unique (refresh_hash=?) |
| 55 | `UPDATE oauth_token SET rotated_at = ?2 WHERE id = ?1 AND rotated_at IS NULL` | identity/auth/token.rs:220 | per OAuth exchange / refresh | (same) | SEARCH oauth_token oauth_token pk/unique (id=?) |
| 56 | `SELECT t.id, t.access_hash, t.grant_id, g.account_id FROM oauth_token t JOIN agent_grant g ON...` | identity/auth/token.rs:249 | per OAuth exchange / refresh | (same) | MULTI-INDEX OR; INDEX 1; SEARCH t oauth_token pk/unique (access_hash=?); INDEX 2; SEARCH t oauth_token pk/unique (refresh_hash=?); SEARCH g agent_grant pk/unique (id=?) |
| 57 | `UPDATE oauth_token SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL` | identity/auth/token.rs:257 | per OAuth exchange / refresh | (same) | SEARCH oauth_token oauth_token pk/unique (id=?) |
| 58 | `SELECT t.access_expires_at, t.revoked_at, g.id AS grant_id, g.account_id, g.revoked_at AS gra...` | identity/auth/token.rs:305 | gateway KV miss for OAuth access tokens | (same) | SEARCH t oauth_token pk/unique (access_hash=?); SEARCH g agent_grant pk/unique (id=?); SEARCH a account pk/unique (id=?) |
| 59 | `UPDATE agent_grant SET last_used_at = ?2 WHERE id = ?1` | identity/auth/token.rs:335 | gateway KV miss for OAuth access tokens | (same) | SEARCH agent_grant agent_grant pk/unique (id=?) |
| 60 | `DELETE FROM passkey_challenge WHERE challenge IN (SELECT challenge FROM passkey_challenge WHE...` | identity/auth/passkeys.rs:43 | per sign-in | SEARCH passkey_challenge passkey_challenge_expires (expires_at<?) | SEARCH passkey_challenge COVERING passkey_challenge pk/unique (challenge=?); LIST SUBQUERY 1; SEARCH passkey_challenge passkey_challenge_expires (expires_at<?) |
| 61 | `INSERT INTO passkey_challenge (challenge, purpose, account_id, created_at, expires_at) VALUES...` | identity/auth/passkeys.rs:50 | per sign-in | (same) | insert, no read |
| 62 | `UPDATE passkey_challenge SET used_at = ?2 WHERE challenge = ?1 AND purpose = ?3 AND used_at I...` | identity/auth/passkeys.rs:74 | per sign-in | (same) | SEARCH passkey_challenge passkey_challenge pk/unique (challenge=?) |
| 63 | `SELECT p.id AS pid, p.public_key, p.sign_count, a.id, a.email, a.name, a.status, a.created_at...` | identity/auth/passkeys.rs:184 | per sign-in | (same) | SEARCH p passkey pk/unique (credential_id=?); SEARCH a account pk/unique (id=?) |
| 64 | `UPDATE passkey SET sign_count = ?2, last_used_at = ?3 WHERE id = ?1 AND sign_count <= ?2` | identity/auth/passkeys.rs:202 | per sign-in | (same) | SEARCH passkey passkey pk/unique (id=?) |
| 65 | `SELECT credential_id FROM passkey WHERE account_id = ?1` | identity/auth/passkeys.rs:232 | per sign-in | (same) | SEARCH passkey passkey_account (account_id=?) |
| 66 | `SELECT COUNT(*) AS n FROM passkey WHERE account_id = ?1` | identity/auth/passkeys.rs:335 | per sign-in | (same) | SEARCH passkey COVERING passkey_account (account_id=?) |
| 67 | `SELECT COUNT(*) AS n FROM passkey WHERE credential_id = ?1` | identity/auth/passkeys.rs:361 | per sign-in | (same) | SEARCH passkey COVERING passkey pk/unique (credential_id=?) |
| 68 | `INSERT INTO passkey (id, account_id, credential_id, public_key, alg, sign_count, name, transp...` | identity/auth/passkeys.rs:372 | per sign-in | (same) | insert, no read |
| 69 | `SELECT id, name, created_at, last_used_at FROM passkey WHERE account_id = ?1 ORDER BY created...` | identity/auth/passkeys.rs:402 | per sign-in | (same) | SEARCH passkey passkey_account (account_id=?) |
| 70 | `DELETE FROM passkey WHERE id = ?1 AND account_id = ?2` | identity/auth/passkeys.rs:417 | per sign-in | (same) | SEARCH passkey passkey pk/unique (id=?) |
| 71 | `INSERT INTO feedback (id, request_id, account_id, api_id, api_version, status, kind, message,...` | feedback/feedback/lib.rs:26 | per feedback report | (same) | insert, no read |
| 72 | `SELECT id, request_id, account_id, api_id, api_version, status, kind, message, expected, agen...` | feedback/feedback/lib.rs:80 | admin / dashboard list | SEARCH feedback feedback_account (account_id=? AND created_at<?); USE TEMP B-TREE FOR LAST TERM OF ORDER BY | SEARCH feedback feedback_account_time (account_id=? AND created_at<?) |
| 73 | `SELECT id, request_id, account_id, api_id, api_version, status, kind, message, expected, agen...` | feedback/feedback/lib.rs:91 | admin / dashboard list | SCAN feedback; USE TEMP B-TREE FOR ORDER BY | SEARCH feedback feedback_time (created_at<?) |
| 74 | `INSERT INTO usage_minute (account_id, mode, api_id, api_version, key_id, minute, calls, ok, e...` | usage/indexer/lib.rs:22 | indexer, per queue batch (up to 100 events, at least every 5 s) | SEARCH usage_call usage_call_account (account_id=? AND mode=?); USE TEMP B-TREE FOR GROUP BY | SEARCH usage_call usage_call_recent (account_id=? AND mode=? AND ts>? AND ts<?); USE TEMP B-TREE FOR GROUP BY |
| 75 | `INSERT OR IGNORE INTO usage_call (event_id, account_id, mode, ts, minute, api_id, api_version...` | usage/indexer/lib.rs:29 | indexer, per queue batch (up to 100 events, at least every 5 s) | (same) | insert, no read |
| 76 | `DELETE FROM usage_call WHERE event_id IN (SELECT event_id FROM usage_call WHERE ts < ?1 LIMIT...` | usage/indexer/lib.rs:33 | indexer, per queue batch (up to 100 events, at least every 5 s) | (same) | SEARCH usage_call COVERING usage_call pk/unique (event_id=?); LIST SUBQUERY 1; SEARCH usage_call usage_call_ts (ts<?) |
| 77 | `DELETE FROM usage_minute WHERE (account_id, mode, api_id, api_version, key_id, minute) IN (SE...` | usage/indexer/lib.rs:38 | indexer, per queue batch (up to 100 events, at least every 5 s) | new statement | SEARCH usage_minute USING PRIMARY KEY (account_id=? AND mode=? AND api_id=? AND api_version=? AND key_id=? AND minute=?); LIST SUBQUERY 2; SEARCH usage_minute COVERING usage_minute_window (account_id=? AND mode=? AND minute<?) |
| 78 | `SELECT CAST(minute / 86400000 AS INTEGER) AS day, SUM(calls) AS calls, SUM(errors) AS errors,...` | usage/read/lib.rs:63 | dashboard read | SEARCH usage_minute usage_minute_account (account_id=? AND mode=? AND minute>?); USE TEMP B-TREE FOR GROUP BY | SEARCH usage_minute COVERING usage_minute_window (account_id=? AND mode=? AND minute>?); USE TEMP B-TREE FOR GROUP BY |
| 79 | `SELECT api_id AS id, SUM(calls) AS calls, SUM(credits) AS credits FROM usage_minute WHERE acc...` | usage/read/lib.rs:69 | dashboard read | SEARCH usage_minute usage_minute_account (account_id=? AND mode=? AND minute>?); USE TEMP B-TREE FOR GROUP BY | SEARCH usage_minute COVERING usage_minute_window (account_id=? AND mode=? AND minute>?); USE TEMP B-TREE FOR GROUP BY |
| 80 | `SELECT key_id AS id, SUM(calls) AS calls, SUM(credits) AS credits FROM usage_minute WHERE acc...` | usage/read/lib.rs:75 | dashboard read | SEARCH usage_minute usage_minute_account (account_id=? AND mode=? AND minute>?); USE TEMP B-TREE FOR GROUP BY | SEARCH usage_minute COVERING usage_minute_window (account_id=? AND mode=? AND minute>?); USE TEMP B-TREE FOR GROUP BY |
| 81 | `SELECT ts, event_id AS request_id, api_id, key_id, status, credits, latency_ms FROM usage_cal...` | usage/read/lib.rs:89 | dashboard read | SEARCH usage_call usage_call_account (account_id=? AND mode=?); USE TEMP B-TREE FOR LAST TERM OF ORDER BY | SEARCH usage_call usage_call_recent (account_id=? AND mode=?) |
| 82 | `INSERT INTO admin_outbox (id, body, attempts, next_attempt_at, created_at) VALUES (?1, ?2, 0,...` | billing/billing/odoo.rs:54 | per paid order / cancel | (same) | insert, no read |
| 83 | `SELECT id, body, attempts FROM admin_outbox WHERE delivered_at IS NULL AND next_attempt_at <=...` | billing/billing/odoo.rs:121 | after each billing request, when Odoo is configured, and every 15 min | SEARCH admin_outbox admin_outbox_due (delivered_at=? AND next_attempt_at<?); USE TEMP B-TREE FOR ORDER BY | SEARCH admin_outbox admin_outbox_pending (next_attempt_at<?) |
| 84 | `UPDATE admin_outbox SET delivered_at = ?2 WHERE id = ?1` | billing/billing/odoo.rs:138 | after each billing request, when Odoo is configured, and every 15 min | (same) | SEARCH admin_outbox admin_outbox pk/unique (id=?) |
| 85 | `UPDATE admin_outbox SET attempts = attempts + 1, next_attempt_at = ?2 WHERE id = ?1` | billing/billing/odoo.rs:147 | after each billing request, when Odoo is configured, and every 15 min | (same) | SEARCH admin_outbox admin_outbox pk/unique (id=?) |
| 86 | `UPDATE subscription SET period_start = ?3, period_end = ?4, updated_at = ?5 WHERE account_id ...` | billing/billing/fulfil.rs:375 | every 15 min (billing.periods) | (same) | SEARCH subscription subscription pk/unique (account_id=?) |
| 87 | `SELECT json FROM account WHERE id = 1` | billing/billing/do_account.rs:119 | AccountDO, per API call (reserve, commit) | (same) | SEARCH account USING INTEGER PRIMARY KEY (rowid=?) |
| 88 | `INSERT INTO account (id, json) VALUES (1, ?) ON CONFLICT(id) DO UPDATE SET json = excluded.json` | billing/billing/do_account.rs:134 | AccountDO, per API call (reserve, commit) | (same) | insert, no read |
| 89 | `SELECT json FROM reservation WHERE id = ?` | billing/billing/do_account.rs:141 | AccountDO, per API call (reserve, commit) | (same) | SEARCH reservation reservation pk/unique (id=?) |
| 90 | `SELECT COUNT(*) AS n FROM reservation` | billing/billing/do_account.rs:148 | AccountDO alarm / state view | SCAN reservation COVERING reservation pk/unique | SCAN reservation COVERING reservation_expires |
| 91 | `INSERT OR REPLACE INTO reservation (id, expires_at, json) VALUES (?, ?, ?)` | billing/billing/do_account.rs:242 | AccountDO, per API call (reserve, commit) | (same) | insert, no read |
| 92 | `DELETE FROM reservation WHERE id = ?` | billing/billing/do_account.rs:307 | AccountDO, per API call (reserve, commit) | (same) | SEARCH reservation reservation pk/unique (id=?) |
| 93 | `INSERT INTO usage_hour (hour, credits, calls) VALUES (?, ?, 1) ON CONFLICT(hour) DO UPDATE SE...` | billing/billing/do_account.rs:312 | AccountDO, per API call (reserve, commit) | (same) | insert, no read |
| 94 | `DELETE FROM reservation WHERE id = ?` | billing/billing/do_account.rs:333 | AccountDO, per API call (reserve, commit) | (same) | SEARCH reservation reservation pk/unique (id=?) |
| 95 | `SELECT COUNT(*) AS n FROM grant_ref WHERE ref = ?` | billing/billing/do_account.rs:351 | AccountDO grant (per grant) | (same) | SEARCH grant_ref COVERING grant_ref pk/unique (ref=?) |
| 96 | `INSERT INTO grant_ref (ref, at) VALUES (?, ?)` | billing/billing/do_account.rs:361 | AccountDO grant (per grant) | (same) | insert, no read |
| 97 | `SELECT json FROM reservation WHERE expires_at <= ?` | billing/billing/do_account.rs:408 | AccountDO alarm / state view | SCAN reservation | SEARCH reservation reservation_expires (expires_at<?) |
| 98 | `DELETE FROM reservation WHERE id = ?` | billing/billing/do_account.rs:417 | AccountDO, per API call (reserve, commit) | (same) | SEARCH reservation reservation pk/unique (id=?) |
| 99 | `SELECT MIN(expires_at) AS next FROM reservation` | billing/billing/do_account.rs:430 | AccountDO alarm / state view | SEARCH reservation | SEARCH reservation COVERING reservation_expires |
| 100 | `SELECT hour, credits, calls FROM usage_hour WHERE credits != flushed_credits OR calls != flus...` | billing/billing/do_account.rs:451 | AccountDO flush alarm (per active account, 10 s after a commit) | (same) | SCAN usage_hour |
| 101 | `INSERT INTO credit_ledger (account_id, mode, delta, bucket, reason, calls, ref, created_at) V...` | billing/billing/do_account.rs:466 | AccountDO flush alarm (per active account, 10 s after a commit) | (same) | insert, no read |
| 102 | `UPDATE usage_hour SET flushed_credits = ?, flushed_calls = ? WHERE hour = ?` | billing/billing/do_account.rs:473 | AccountDO flush alarm (per active account, 10 s after a commit) | (same) | SEARCH usage_hour USING INTEGER PRIMARY KEY (rowid=?) |
| 103 | `DELETE FROM usage_hour WHERE hour < ? AND credits = flushed_credits AND calls = flushed_calls` | billing/billing/do_account.rs:478 | AccountDO flush alarm (per active account, 10 s after a commit) | (same) | SEARCH usage_hour USING INTEGER PRIMARY KEY (rowid<?) |
| 104 | `SELECT account_id, plan_id, billing, status, period_start, period_end, paid_until, cancel_at_...` | billing/billing/store.rs:65 | per billing request / webhook | (same) | SEARCH subscription subscription pk/unique (account_id=?) |
| 105 | `SELECT account_id, plan_id, billing, status, period_start, period_end, paid_until, cancel_at_...` | billing/billing/store.rs:77 | per billing request / webhook | (same) | SEARCH subscription subscription_provider (provider_ref=?) |
| 106 | `INSERT OR REPLACE INTO subscription (account_id, plan_id, billing, status, period_start, peri...` | billing/billing/store.rs:87 | per billing request / webhook | (same) | insert, no read |
| 107 | `SELECT account_id, plan_id, billing, status, period_start, period_end, paid_until, cancel_at_...` | billing/billing/store.rs:124 | per billing request / webhook | SEARCH subscription subscription_period (period_end<?) | SEARCH subscription subscription_period (period_end<?); CORRELATED SCALAR SUBQUERY 1; SEARCH w COVERING webhook_event pk/unique (id=?) |
| 108 | `INSERT INTO billing_order (id, account_id, kind, status, plan_id, billing, credits, list_usd_...` | billing/billing/store.rs:181 | per billing request / webhook | (same) | insert, no read |
| 109 | `SELECT id, account_id, kind, status, plan_id, billing, credits, list_usd_cents, discount_usd_...` | billing/billing/store.rs:213 | per billing request / webhook | (same) | SEARCH billing_order billing_order pk/unique (id=?) |
| 110 | `SELECT id, account_id, kind, status, plan_id, billing, credits, list_usd_cents, discount_usd_...` | billing/billing/store.rs:222 | per billing request / webhook | SEARCH billing_order billing_order_account (account_id=?); USE TEMP B-TREE FOR LAST TERM OF ORDER BY | SEARCH billing_order billing_order_account_time (account_id=?) |
| 111 | `SELECT id, account_id, kind, status, plan_id, billing, credits, list_usd_cents, discount_usd_...` | billing/billing/store.rs:238 | per billing request / webhook | (same) | SEARCH billing_order billing_order_updated (updated_at>?) |
| 112 | `UPDATE billing_order SET provider_ref = ?2, updated_at = ?3 WHERE id = ?1` | billing/billing/store.rs:254 | per billing request / webhook | (same) | SEARCH billing_order billing_order pk/unique (id=?) |
| 113 | `UPDATE billing_order SET status = 'paid', paid_at = ?2, updated_at = ?2 WHERE id = ?1 AND sta...` | billing/billing/store.rs:265 | per billing request / webhook | (same) | SEARCH billing_order billing_order pk/unique (id=?) |
| 114 | `UPDATE billing_order SET status = 'pending', paid_at = NULL, updated_at = ?2 WHERE id = ?1 AN...` | billing/billing/store.rs:276 | per billing request / webhook | (same) | SEARCH billing_order billing_order pk/unique (id=?) |
| 115 | `INSERT OR IGNORE INTO webhook_event (id, provider, type, received_at) VALUES (?1, 'internal',...` | billing/billing/store.rs:287 | per payment webhook / grant | (same) | insert, no read |
| 116 | `DELETE FROM webhook_event WHERE id IN (SELECT id FROM webhook_event WHERE provider <> 'intern...` | billing/billing/store.rs:309 | daily cron task (DEC-035) | new statement | SEARCH webhook_event COVERING webhook_event pk/unique (id=?); LIST SUBQUERY 1; SEARCH webhook_event webhook_event_provider_received (received_at<?) |
| 117 | `DELETE FROM admin_outbox WHERE id IN (SELECT id FROM admin_outbox WHERE delivered_at IS NOT N...` | billing/billing/store.rs:314 | daily cron task (DEC-035) | new statement | SEARCH admin_outbox COVERING admin_outbox pk/unique (id=?); LIST SUBQUERY 1; SEARCH admin_outbox admin_outbox_delivered (delivered_at>? AND delivered_at<?) |
| 118 | `SELECT COUNT(*) AS n FROM webhook_event WHERE id = ?1` | billing/billing/store.rs:338 | per payment webhook / grant | (same) | SEARCH webhook_event COVERING webhook_event pk/unique (id=?) |
| 119 | `INSERT OR IGNORE INTO webhook_event (id, provider, type, received_at) VALUES (?1, ?2, ?3, ?4)` | billing/billing/store.rs:354 | per payment webhook / grant | (same) | insert, no read |
| 120 | `INSERT OR IGNORE INTO credit_ledger (account_id, mode, delta, bucket, reason, calls, ref, cre...` | billing/billing/store.rs:375 | per payment webhook / grant | (same) | insert, no read |
| 121 | `SELECT delta, bucket, reason, calls, mode, ref AS ref_, created_at FROM credit_ledger WHERE a...` | billing/billing/store.rs:396 | per billing request / webhook | SEARCH credit_ledger credit_ledger_account_time (account_id=?); USE TEMP B-TREE FOR ORDER BY | SEARCH credit_ledger credit_ledger_account_id (account_id=?) |
| 122 | `INSERT OR IGNORE INTO invoice (id, account_id, order_id, kind, amount_usd_cents, discount_usd...` | billing/billing/store.rs:427 | per billing request / webhook | (same) | insert, no read |
| 123 | `SELECT id, kind, amount_usd_cents, discount_usd_cents, refund_due_usd_cents, overage_credits,...` | billing/billing/store.rs:465 | per billing request / webhook | SEARCH invoice invoice_account (account_id=?); USE TEMP B-TREE FOR LAST TERM OF ORDER BY | SEARCH invoice invoice_account_time (account_id=?) |
| 124 | `SELECT selected, changed_period, extra_slots FROM benefit_state WHERE account_id = ?1` | billing/billing/store.rs:498 | per billing request / webhook | (same) | SEARCH benefit_state benefit_state pk/unique (account_id=?) |
| 125 | `INSERT OR REPLACE INTO benefit_state (account_id, selected, changed_period, extra_slots, upda...` | billing/billing/store.rs:518 | per billing request / webhook | (same) | insert, no read |
| 126 | `SELECT benefit_id, until FROM benefit_trial WHERE account_id = ?1 AND until > ?2 ORDER BY until` | billing/billing/store.rs:534 | per billing request / webhook | (same) | SEARCH benefit_trial benefit_trial_account (account_id=? AND until>?) |
| 127 | `INSERT OR IGNORE INTO benefit_trial (id, account_id, benefit_id, until, created_at) VALUES (?...` | billing/billing/store.rs:557 | per billing request / webhook | (same) | insert, no read |
| 128 | `SELECT ref AS ref_, scope, calls, until FROM free_grant WHERE account_id = ?1 AND (until IS N...` | billing/billing/store.rs:574 | per billing request / webhook | (same) | SEARCH free_grant free_grant_account (account_id=?) |
| 129 | `INSERT OR IGNORE INTO free_grant (ref, account_id, scope, calls, until, created_at) VALUES (?...` | billing/billing/store.rs:600 | per billing request / webhook | (same) | insert, no read |
| 130 | `SELECT pity, pulls_carried, pulls_current, period_best, version FROM draw_state WHERE account...` | billing/billing/store.rs:619 | per billing request / webhook | (same) | SEARCH draw_state draw_state pk/unique (account_id=?) |
| 131 | `INSERT OR IGNORE INTO draw_state (account_id, updated_at) VALUES (?1, ?2)` | billing/billing/store.rs:639 | per billing request / webhook | (same) | insert, no read |
| 132 | `UPDATE draw_state SET pity = ?2, pulls_carried = ?3, pulls_current = ?4, period_best = ?5, ve...` | billing/billing/store.rs:669 | per billing request / webhook | (same) | SEARCH draw_state draw_state pk/unique (account_id=?) |
| 133 | `INSERT INTO draw (id, account_id, period_start, rarity, reward_id, pity_before, pity_after, g...` | billing/billing/store.rs:685 | per billing request / webhook | (same) | SCAN CONSTANT ROW; SCALAR SUBQUERY 1; SEARCH draw_state draw_state pk/unique (account_id=?) |
| 134 | `UPDATE draw_state SET pity = ?2, pulls_carried = ?3, pulls_current = ?4, period_best = ?5, ve...` | billing/billing/store.rs:716 | per billing request / webhook | (same) | SEARCH draw_state draw_state pk/unique (account_id=?) |
| 135 | `SELECT id, rarity, reward_id, pity_before, pity_after, guaranteed, created_at FROM draw WHERE...` | billing/billing/store.rs:745 | per billing request / webhook | SEARCH draw draw_account (account_id=?); USE TEMP B-TREE FOR LAST TERM OF ORDER BY | SEARCH draw draw_account_time (account_id=?) |
| 136 | `SELECT id, rarity, reward_id, pity_before, pity_after, guaranteed, created_at FROM draw WHERE...` | billing/billing/store.rs:755 | per billing request / webhook | SEARCH draw draw_account (account_id=?); USE TEMP B-TREE FOR LAST TERM OF ORDER BY | SEARCH draw draw_unapplied (account_id=?) |
| 137 | `UPDATE draw SET applied = 1 WHERE id = ?1` | billing/billing/store.rs:765 | per billing request / webhook | (same) | SEARCH draw draw pk/unique (id=?) |
| 138 | `SELECT COUNT(*) AS n, MAX(last_used_at) AS last FROM api_key WHERE account_id = ?1 AND revoke...` | billing/billing/store.rs:781 | dashboard (billing state) | (same) | SEARCH api_key api_key_account (account_id=?) |
