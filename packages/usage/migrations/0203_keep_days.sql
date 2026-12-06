-- How many days the account may look back at this request (the benefit
-- `logs_30d` raises it; `plans.json` `logs` sets the base). The gateway puts the
-- number in the raw event from the account's settings at request time. Rows
-- written before this column keep the 30 days the index always had.
ALTER TABLE usage_call ADD COLUMN keep_days INTEGER NOT NULL DEFAULT 30;
