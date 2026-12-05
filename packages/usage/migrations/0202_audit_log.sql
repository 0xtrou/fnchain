-- Audit log (ADR-031). Written only by the indexer.
-- `usage_call` becomes the slim index of the log: one row per request, no
-- bodies. The request and response live in R2 `RAW` at `audit/{account}/{yyyy}/{mm}/{dd}/{request}.json`.
-- Rows are kept 30 days (was 7); the indexer prunes them.

ALTER TABLE usage_call ADD COLUMN method TEXT NOT NULL DEFAULT '';
ALTER TABLE usage_call ADD COLUMN path TEXT NOT NULL DEFAULT '';
ALTER TABLE usage_call ADD COLUMN error_code TEXT;
ALTER TABLE usage_call ADD COLUMN channel TEXT NOT NULL DEFAULT 'http';
-- 1 when an audit object exists in R2 for the request.
ALTER TABLE usage_call ADD COLUMN has_exchange INTEGER NOT NULL DEFAULT 0;

-- The log reads an account's calls newest first, with or without a mode filter.
-- `usage_call_recent` starts with `mode`, so it cannot serve that order.
CREATE INDEX usage_call_account_time ON usage_call(account_id, ts, event_id);
