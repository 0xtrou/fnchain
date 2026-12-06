-- Index fixes found by `bun scripts/check-sql-plans.ts` (performance-and-indexes.md).
-- Written only by the feedback Worker.

-- Lists order by (created_at DESC, id DESC); id was missing, so every page sorted.
CREATE INDEX feedback_account_time ON feedback(account_id, created_at, id);
DROP INDEX IF EXISTS feedback_account;

-- The admin list over all accounts scanned the table.
CREATE INDEX feedback_time ON feedback(created_at, id);
