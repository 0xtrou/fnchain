-- Edge security (ADR-033) in D1 `core`. Written only by the security Worker.
-- Times are Unix milliseconds.

-- Bans: the owner's manual action from the Odoo admin. The guard never writes one.
CREATE TABLE security_bans (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('ip', 'fp', 'email', 'email_domain', 'account')),
  -- Normalized: a canonical address, lower-case fingerprint, email or domain, or an account id.
  value TEXT NOT NULL,
  note TEXT,
  created_by TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE (kind, value)
);
-- The admin list pages by (created_at, id), with or without a kind.
CREATE INDEX security_bans_time ON security_bans(created_at, id);
CREATE INDEX security_bans_kind_time ON security_bans(kind, created_at, id);

-- Watch events: the only traffic the guard records (severe signatures and bursts).
CREATE TABLE security_events (
  id TEXT PRIMARY KEY,
  created_at INTEGER NOT NULL,
  surface TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('severe', 'burst')),
  signature_id TEXT NOT NULL,
  signature_label TEXT NOT NULL,
  ip TEXT NOT NULL,
  fp TEXT NOT NULL,
  browser_like INTEGER NOT NULL,
  ban_candidate INTEGER NOT NULL,
  cross_site INTEGER NOT NULL,
  status INTEGER NOT NULL,
  method TEXT NOT NULL,
  -- Path and query, redacted on the edge.
  path TEXT NOT NULL,
  -- JSON: ASN, AS organization, country, city, colo.
  network TEXT NOT NULL,
  -- JSON: fingerprint components (TLS digests and profile headers).
  components TEXT NOT NULL,
  -- JSON: request headers that are safe to store.
  headers TEXT NOT NULL
);
-- The admin list and the Odoo sync page by (created_at, id), optionally for one
-- address, fingerprint or signature. created_at alone serves the retention cleanup.
CREATE INDEX security_events_time ON security_events(created_at, id);
CREATE INDEX security_events_ip ON security_events(ip, created_at, id);
CREATE INDEX security_events_fp ON security_events(fp, created_at, id);
CREATE INDEX security_events_signature ON security_events(signature_id, created_at, id);

-- The owner's switches, one row.
CREATE TABLE security_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  hard_ban INTEGER NOT NULL DEFAULT 0,
  auto_watch INTEGER NOT NULL DEFAULT 1,
  updated_by TEXT,
  updated_at INTEGER NOT NULL DEFAULT 0
);
INSERT INTO security_settings (id) VALUES (1);
