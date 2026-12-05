-- Index fixes found by `bun scripts/check-sql-plans.ts` (performance-and-indexes.md).
-- Written only by the indexer.

-- Recent calls: `WHERE account_id = ? AND mode = ? ORDER BY ts DESC, event_id DESC LIMIT n`
-- read the account's whole history to sort it. With event_id last the index
-- is already in that order and the read stops after n rows.
CREATE INDEX usage_call_recent ON usage_call(account_id, mode, ts, event_id);
DROP INDEX IF EXISTS usage_call_account;

-- Dashboard aggregates: a covering index over the time window. The three
-- aggregate queries read it alone, with no lookup into the table.
CREATE INDEX usage_minute_window ON usage_minute(account_id, mode, minute, api_id, key_id, calls, errors, credits);
DROP INDEX IF EXISTS usage_minute_account;
