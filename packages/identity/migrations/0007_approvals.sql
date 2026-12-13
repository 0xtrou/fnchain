-- Approvals for sensitive changes asked for from the Fnchain CLI (ADR-036).
-- Written by the auth Worker; billing consumes its own actions through
-- `/internal/approvals/consume`. Times are Unix milliseconds.
CREATE TABLE approval (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES account(id),
  -- The CLI connection (agent grant) that asked; only it can use the approval.
  grant_id TEXT NOT NULL REFERENCES agent_grant(id),
  action TEXT NOT NULL,
  -- Canonical JSON of the change and its hash with the action.
  payload TEXT NOT NULL,
  payload_hash TEXT NOT NULL,
  summary TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'denied', 'used', 'cancelled')),
  created_at INTEGER NOT NULL,
  -- Pending: deadline to approve. Approved: deadline to use.
  expires_at INTEGER NOT NULL,
  decided_at INTEGER,
  used_at INTEGER
);
CREATE INDEX approval_account ON approval(account_id, created_at);
CREATE INDEX approval_pending ON approval(account_id, status, expires_at);
