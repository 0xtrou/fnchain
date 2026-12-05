-- Sign-in with Google, Apple and X. Written only by the auth Worker.
-- Times are Unix milliseconds.

-- One row per provider account that signed in, linked to our account.
CREATE TABLE social_identity (
  provider TEXT NOT NULL CHECK (provider IN ('google', 'apple', 'x')),
  subject TEXT NOT NULL,
  account_id TEXT NOT NULL REFERENCES account(id),
  email TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_login_at INTEGER NOT NULL,
  PRIMARY KEY (provider, subject)
);
CREATE INDEX social_identity_account ON social_identity(account_id);

-- Authorization requests in flight: hashed state, PKCE verifier and nonce.
-- Single use, 10 minutes.
CREATE TABLE social_state (
  hash TEXT PRIMARY KEY,
  provider TEXT NOT NULL,
  verifier TEXT NOT NULL,
  nonce TEXT NOT NULL,
  next TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);
CREATE INDEX social_state_expires ON social_state(expires_at);

-- A social sign-in creates the account before the token is verified, so the
-- token remembers it to report `new_account` from /v1/auth/verify.
ALTER TABLE magic_link ADD COLUMN new_account INTEGER NOT NULL DEFAULT 0;
