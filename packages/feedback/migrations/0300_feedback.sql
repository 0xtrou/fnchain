-- Feedback reports in D1 `core` (ADR-016, ADR-026). Written only by the feedback Worker.
-- Times are Unix milliseconds.
CREATE TABLE feedback (
  id TEXT PRIMARY KEY,
  -- One report per request: a second submit hits this and is answered
  -- feedback.already_submitted.
  request_id TEXT NOT NULL UNIQUE,
  -- NULL for calls that carried no key.
  account_id TEXT,
  -- NULL when the request matched no API.
  api_id TEXT,
  api_version INTEGER NOT NULL DEFAULT 0,
  -- HTTP status the reported response had.
  status INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('bug', 'wrong_result', 'docs', 'error_message', 'feature', 'idea', 'other')),
  message TEXT NOT NULL,
  expected TEXT,
  agent TEXT,
  created_at INTEGER NOT NULL
);
CREATE INDEX feedback_account ON feedback(account_id, created_at DESC);
CREATE INDEX feedback_api ON feedback(api_id, api_version, created_at DESC);
