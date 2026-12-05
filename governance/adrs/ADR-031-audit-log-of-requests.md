# ADR-031 · Audit log of requests

- Status: Accepted
- Date: 2026-12-05
- Decided by: founder ([DEC-045](../decisions/DEC-045-audit-log-feedback-tickets-mobile-bleed.md)); design by the agent
- Depends on: ADR-006, ADR-015, ADR-016, ADR-019, ADR-020, ADR-026

## Context
DEC-045 asks for an audit log: a signed-in account sees its own API requests with the request and the response, in a table it can query and filter. The raw data lives on R2. Two rules stay as they are: the only per-request write is one raw event (ADR-015), and the platform never stores keys, seeds or mnemonics (ADR-006). The feedback URL of a response is a one-time credential (ADR-026) and must not be stored.

## Decision
1. **The exchange rides in the one raw event.** `RawEvent` gets an optional `exchange` (`serde(default)`, so old events still parse): method, path with query string, request headers and body, response headers and body. The gateway builds it after the response is sent (`ctx.wait_until`). No new write on the request path.
2. **What is kept** (`snapfzz_shared_core::exchange`):
   - request headers: not `Authorization`, `Cookie`, nor any header whose name holds key, secret, token, auth, signature, password, session or credential; not `cf-*` or `x-forwarded-*` (client addresses);
   - response headers: the headers as sent, minus the same list, so never `X-Feedback-Url`; `error.feedback_url` is cut from the body and any string with a feedback path is replaced;
   - bodies: each cut to 32 KB of JSON-escaped text with `bytes` (original size), `truncated` and `redacted` flags; header values 512 bytes, 32 headers a side, path 512 bytes. The worst case is below 110 KB, under the 128 KB queue message (MEM-024), and a unit test pins it.
3. **Redaction** uses the key detector of the feedback domain, moved to `snapfzz_shared_core::secrets` (feedback re-exports it; behaviour and tests unchanged). JSON is cleaned value by value (strings, numeric arrays that look like a keypair, word arrays that look like a recovery phrase), and fields named like private key, secret, seed, mnemonic, passphrase, password, API key or token have their value replaced; other text is cleaned line by line. Replacements read `[redacted: why]`. It is best effort, like the feedback check: it narrows what is stored, it is not a promise that nothing sensitive is in a body. Transaction hashes and signatures are kept: the detector only counts them next to a word such as "private key".
4. **R2 object per request.** The indexer writes `audit/{account_id}/{yyyy}/{mm}/{dd}/{request_id}.json` into the `RAW` bucket (`snapfzz-raw`) for each event that has an exchange: metadata plus `request` and `response`. The key comes from the event, so a redelivery overwrites the same object (idempotent on `event_id`). The objects are written before the index rows. The batch NDJSON (`raw/...`) no longer repeats the exchange.
5. **D1 keeps a slim index.** Migration `usage/0202_audit_log.sql` adds `method`, `path`, `error_code`, `channel` and `has_exchange` to `usage_call` and the index `usage_call_account_time(account_id, ts, event_id)`. No bodies. `usage_call` retention goes from 7 to 30 days (`CALL_RETENTION_MS`); the indexer prunes as before. Late events (older than 29 days) are archived but get no row and no audit object.
6. **Read endpoints** on `snapfzz-usage-read`; the account id only from the session (auth Worker), never from the request:
   - `GET /v1/logs?mode&q&api&status&key&channel&from&to&sort&dir&cursor&limit`: rows, `next_cursor`, `total` and facet counts (api, status class, key, channel, mode). Lists are comma-separated; `status` is `2xx`, `4xx`, `5xx` or a code; `from` and `to` are Unix ms or RFC 3339; `sort` is one column of a fixed list; the cursor is keyset on the sort column and the request id, tied to the sort and direction. Facet counts ignore their own filter so the other options stay visible. All SQL is built from fixed text and numbered parameters.
   - `GET /v1/logs/{request_id}`: the index row is read for the account first, then the object by the key built from that row; a request of another account reads as not found.
   - New errors (ADR-020): `usage.invalid_filter`, `usage.invalid_cursor`, `usage.log_not_found`, `usage.log_expired`.
7. **Web** `/app/logs` (table with the Gumpbox table rules, state in the URL) and `/app/logs/[id]` (breadcrumb, metadata, headers and bodies as formatted JSON with copy buttons).

## Consequences
- Costs per request: one more queue payload (up to about 100 KB, one message), one R2 write per request in the indexer, one more D1 index row (usage_call has 4 indexes, 5 rows written per call). Queue operations are unchanged.
- The table can be filtered for 30 days. Sorting by a column other than time reads the account's rows in the window and sorts them; filters are cheap, large accounts sort slowly. If it hurts, add a covering index per sort or limit the window.
- **Retention of the objects is not enforced yet.** The bucket rule is 400 days (`r2_expire_days`), so audit objects outlive the 30-day index. They cannot be opened after 30 days, but they exist. A prefix rule that expires `audit/` after 31 days is a deploy step (the lifecycle command takes a prefix); decide the object retention before launch.
- Bodies are stored for every call, success or failure, so the redaction above is part of the product's privacy story. Account deletion does not remove audit objects yet.
- A cut body is not valid JSON; the page shows it as text with a note.
- Mock mode (`SNAPFZZ_MOCK=1`) answers `/app/logs` from `lib/api/mock-logs.ts`.
