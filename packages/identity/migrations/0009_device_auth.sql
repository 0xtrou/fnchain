-- Device sign-in (RFC 8628, ADR-038). One row per code pair: the CLI polls with the
-- device code (stored as a hash), the person enters the user code on the website.
-- status: pending, allowed, denied, used. grant_id is set when the person allows it.
CREATE TABLE device_auth (
  device_hash TEXT PRIMARY KEY,
  user_code TEXT NOT NULL UNIQUE,
  client_id TEXT NOT NULL,
  scopes TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'allowed', 'denied', 'used')),
  account_id TEXT REFERENCES account(id),
  grant_id TEXT REFERENCES agent_grant(id),
  interval_s INTEGER NOT NULL,
  last_poll_at INTEGER,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
CREATE INDEX device_auth_account ON device_auth(account_id);
CREATE INDEX device_auth_grant ON device_auth(grant_id);
CREATE INDEX device_auth_expires ON device_auth(expires_at);
