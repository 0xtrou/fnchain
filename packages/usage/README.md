# usage

Raw events to per-minute usage.

- `core/`: pure aggregation (`aggregate`, `cells`, `ndjson`), range parsing, summary.
- `workers/indexer` (`fnchain-usage-indexer`): consumes Queue `fnchain-raw-events`, writes NDJSON and one audit object per request to R2 `RAW` under `{account_id}/{yyyy}/{mm}/{dd}/{request}.json`, fills D1 `usage_call` (slim log index, 1 year) and `usage_minute`. Idempotent on `event_id`.
- `workers/read` (`fnchain-usage-read`, port 8790): `GET /v1/usage`, `GET /v1/usage/calls` (console-api §5), `GET /v1/logs` and `GET /v1/logs/{request_id}` (audit log, ADR-031; reads R2 `RAW`). Session resolved through identity.
- `core/src/logs.rs`, `audit.rs`: log filters, cursor, SQL and the R2 object (pure).
- `migrations/0200_usage.sql`: `usage_call`, `usage_minute`; `0202_audit_log.sql`: log index columns.

Credits in `usage_minute` are the list price of 2xx calls. Run: `bun run dev:stack`, then `bun run test:e2e`.
