-- OAuth for MCP apps and connected apps (agent-connect-oauth.md, console-api.md §3.1).
-- Written only by the auth Worker. Times are Unix milliseconds.

-- A client is known by DCR (random id) or by its client metadata document URL.
CREATE TABLE oauth_client (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('dcr', 'cimd')),
  name TEXT NOT NULL,
  redirect_uris TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  fetched_at INTEGER NOT NULL
);
CREATE INDEX oauth_client_created ON oauth_client(kind, created_at);

-- What the person approved: one active grant per account and client.
-- Shown as a connection in the dashboard. Its id is the `key_id` of its tokens.
CREATE TABLE agent_grant (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES account(id),
  client_id TEXT NOT NULL,
  client_name TEXT NOT NULL,
  scopes TEXT NOT NULL,
  daily_limit_usd_cents INTEGER,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER,
  revoked_at INTEGER
);
CREATE INDEX agent_grant_account ON agent_grant(account_id, created_at);
CREATE UNIQUE INDEX agent_grant_active ON agent_grant(account_id, client_id) WHERE revoked_at IS NULL;

-- Authorization codes: hashed, single use, 10 minutes.
CREATE TABLE oauth_code (
  hash TEXT PRIMARY KEY,
  grant_id TEXT NOT NULL REFERENCES agent_grant(id),
  client_id TEXT NOT NULL,
  redirect_uri TEXT NOT NULL,
  scopes TEXT NOT NULL,
  code_challenge TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);

-- One row per issued access and refresh pair. Refresh tokens rotate: using one
-- sets `rotated_at` and inserts the next pair.
CREATE TABLE oauth_token (
  id TEXT PRIMARY KEY,
  grant_id TEXT NOT NULL REFERENCES agent_grant(id),
  access_hash TEXT NOT NULL UNIQUE,
  refresh_hash TEXT NOT NULL UNIQUE,
  scopes TEXT NOT NULL,
  access_expires_at INTEGER NOT NULL,
  refresh_expires_at INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  rotated_at INTEGER,
  revoked_at INTEGER
);
CREATE INDEX oauth_token_grant ON oauth_token(grant_id);
