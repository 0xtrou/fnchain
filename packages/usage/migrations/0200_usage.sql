-- Usage tables in D1 `core` (ADR-015, ADR-016). Written only by the indexer.
-- Times are Unix milliseconds. `minute` is the request start truncated to the minute.

-- One row per raw event, newest 7 days. `event_id` (the request id) makes
-- redelivered events harmless, and the dashboard's recent calls read from it.
CREATE TABLE usage_call (
  event_id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  mode TEXT NOT NULL CHECK (mode IN ('live', 'test')),
  ts INTEGER NOT NULL,
  minute INTEGER NOT NULL,
  api_id TEXT NOT NULL,
  api_version INTEGER NOT NULL,
  key_id TEXT NOT NULL,
  status INTEGER NOT NULL,
  ok INTEGER NOT NULL,
  credits INTEGER NOT NULL,
  latency_ms INTEGER NOT NULL
);
CREATE INDEX usage_call_account ON usage_call(account_id, mode, ts);
CREATE INDEX usage_call_ts ON usage_call(ts);

-- Aggregates by minute. Each cell is recomputed from `usage_call`, so running
-- the same batch twice gives the same numbers.
CREATE TABLE usage_minute (
  account_id TEXT NOT NULL,
  mode TEXT NOT NULL CHECK (mode IN ('live', 'test')),
  api_id TEXT NOT NULL,
  api_version INTEGER NOT NULL,
  key_id TEXT NOT NULL,
  minute INTEGER NOT NULL,
  calls INTEGER NOT NULL,
  ok INTEGER NOT NULL,
  errors INTEGER NOT NULL,
  credits INTEGER NOT NULL,
  PRIMARY KEY (account_id, mode, api_id, api_version, key_id, minute)
) WITHOUT ROWID;
CREATE INDEX usage_minute_account ON usage_minute(account_id, mode, minute);
