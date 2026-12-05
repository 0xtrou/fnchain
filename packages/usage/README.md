# usage

Raw events to per-minute usage.

- `core/`: pure aggregation (`aggregate`, `cells`, `ndjson`), range parsing, summary.
- `workers/indexer` (`snapfzz-usage-indexer`): consumes Queue `snapfzz-raw-events`, writes NDJSON to R2 `RAW`, upserts D1 `usage_minute`. Idempotent on `event_id`.
- `workers/read` (`snapfzz-usage-read`, port 8790): `GET /v1/usage`, `GET /v1/usage/calls` (console-api §5). Session resolved through identity.
- `migrations/0200_usage.sql`: `usage_call`, `usage_minute`.

Credits in `usage_minute` are the list price of 2xx calls. Run: `bun run dev:stack`, then `bun run test:e2e`.
