-- Jobs (ADR-007): queued APIs. A job is created by the gateway's submit call,
-- run by the queue consumer, and its result lives in R2. `input_json` is the
-- validated input (at most 1 MB); `summary_json` is the small answer of the job.

CREATE TABLE IF NOT EXISTS job (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  mode TEXT NOT NULL,
  api_id TEXT NOT NULL,
  api_version INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'succeeded', 'failed', 'cancelled')),
  priority INTEGER NOT NULL DEFAULT 0,
  progress INTEGER NOT NULL DEFAULT 0,
  units INTEGER NOT NULL DEFAULT 0,
  input_json TEXT NOT NULL,
  request_id TEXT NOT NULL,
  idempotency_key TEXT,
  input_hash TEXT NOT NULL,
  key_id TEXT NOT NULL,
  reservation_id TEXT,
  credits INTEGER NOT NULL DEFAULT 0,
  list_credits INTEGER NOT NULL,
  tier TEXT NOT NULL,
  channel TEXT NOT NULL DEFAULT 'http',
  colo TEXT NOT NULL DEFAULT '',
  attempts INTEGER NOT NULL DEFAULT 0,
  summary_json TEXT,
  result_key TEXT,
  result_type TEXT,
  result_bytes INTEGER,
  result_rows INTEGER,
  error_code TEXT,
  error_message TEXT,
  created_at INTEGER NOT NULL,
  started_at INTEGER,
  heartbeat_at INTEGER,
  finished_at INTEGER,
  expires_at INTEGER NOT NULL
);

-- One job per Idempotency-Key and account (NFR-REL-3).
CREATE UNIQUE INDEX IF NOT EXISTS job_idempotency ON job (account_id, mode, idempotency_key);
-- The account's job list, newest first, and its count of active jobs.
CREATE INDEX IF NOT EXISTS job_list ON job (account_id, mode, created_at);
CREATE INDEX IF NOT EXISTS job_active ON job (account_id, mode, status);
-- Is a priority job waiting? And expired results to delete.
CREATE INDEX IF NOT EXISTS job_waiting ON job (status, priority);
CREATE INDEX IF NOT EXISTS job_expiry ON job (expires_at);

CREATE TABLE IF NOT EXISTS upload (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  mode TEXT NOT NULL,
  r2_key TEXT NOT NULL,
  bytes INTEGER NOT NULL,
  -- Lines of the file that are records (a header line is not counted): the size of a job that reads it.
  rows INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS upload_account ON upload (account_id, mode, id);
CREATE INDEX IF NOT EXISTS upload_expiry ON upload (expires_at);
