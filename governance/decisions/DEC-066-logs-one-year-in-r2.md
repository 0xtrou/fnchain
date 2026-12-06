# DEC-066 · Every request log is kept 1 year in R2, under the account id

- Status: Decided
- Date: 2026-12-06
- Decided by: founder, 2026-12-06
- Supersedes: DEC-046 (the retention part: audit objects are no longer kept forever, and the folder is the account id, not its slug)
- Depends on: ADR-031, DEC-040, DEC-045, MEM-041

## Decision
1. **Every account's request logs are kept for 1 year.** The same year applies to every plan; there is no shorter base and no per-account number. The redacted request and response object in R2 and the D1 index row (`usage_call`) both live 365 days.
2. **R2 key is `{account_id}/{yyyy}/{mm}/{dd}/{request_id}.json`.** The folder is the account id as the platform stores it (`acc_` and base62 letters and digits, case kept), not a slug. There is no separate account UUID in the platform; the account id is the stable identifier. The old prefix `audit/` goes away.
3. **Retention is an R2 lifecycle rule**: prefix `acc_`, expire after 365 days, in `deploy/production.json` (`r2_expire_prefix`), applied by `bun scripts/deploy.ts storage`. The D1 index prunes at 365 days (`CALL_RETENTION_MS`).
4. **Perk `logs_export` replaces `logs_30d`.** An account with the benefit can download its whole year as NDJSON, one request per line, from `GET /v1/logs/export` (usage read Worker; the web app links to it from the Logs page). The response streams from an R2 listing under `{account_id}/`, so memory does not grow with the year. Without the benefit the call returns `usage.logs_export_not_included` (403). `logs_30d` also mixed in webhook retry time; that part is gone, and webhooks keep their own 24-hour retry (FR-JOB-5).
5. **The earlier 7-day base with a per-account `keep_days` column is dropped.** Migration `0203_keep_days.sql` was never applied in production and is deleted.

## Consequences
- Storage and D1 grow to a year of traffic: up to about 110 KB per request in R2 (usually a few KB) and one slim row per request in D1. Watch the `usage_call` size; if it grows too large, move the old index rows to R2 listing only (new decision).
- `usage_minute` stays at 100 days. Late events older than 99 days are archived but not aggregated.
- Deploy order: indexer and read Workers together with the key change, then run `scripts/copy-log-keys.ts` (dry run first, then `--apply`) to copy objects written under `audit/{slug}/` to `{account_id}/`. Until the copy runs, old requests show "Stored request and response are gone" in the detail view. After the check, delete `audit/` by hand (the lifecycle rule does not cover it).
- The usage read Worker now calls billing (`GET /internal/perks/{account}`, signed) to check the perk.
- DEC-046 stays as history; its 30-day Logs page and "never delete" rules no longer apply.
