-- Passkeys (WebAuthn) for sign-in. Written only by the auth Worker.
-- Times are Unix milliseconds. Byte fields are base64url without padding.

-- One row per registered credential. `public_key` is the SEC1 uncompressed
-- P-256 point (ES256 only). `id` is ours; `credential_id` is the authenticator's.
CREATE TABLE passkey (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES account(id),
  credential_id TEXT NOT NULL UNIQUE,
  public_key TEXT NOT NULL,
  alg INTEGER NOT NULL,
  sign_count INTEGER NOT NULL DEFAULT 0,
  name TEXT NOT NULL,
  transports TEXT,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER
);
CREATE INDEX passkey_account ON passkey(account_id, created_at);

-- Single-use challenges, 5 minutes. `purpose` is `auth` (sign-in, no account
-- yet) or `register` (bound to the signed-in account that asked).
CREATE TABLE passkey_challenge (
  challenge TEXT PRIMARY KEY,
  purpose TEXT NOT NULL CHECK (purpose IN ('auth', 'register')),
  account_id TEXT REFERENCES account(id),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);
CREATE INDEX passkey_challenge_expires ON passkey_challenge(expires_at);
