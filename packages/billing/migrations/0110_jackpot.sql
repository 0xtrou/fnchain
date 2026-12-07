-- Free public jackpot (DEC-070, ADR-046). Amounts are millicredits.
-- A pot row is created from packages/pricing/jackpot.json on the first spin
-- (id = "{jackpot id}:{pot id}"), so the amounts live only in the config.
CREATE TABLE jackpot_pot (
  id TEXT PRIMARY KEY,
  total INTEGER NOT NULL,
  remaining INTEGER NOT NULL CHECK (remaining >= 0),
  -- What the last spin took and which spin it was, so the spin batch can copy
  -- the amount into its spin row in the same transaction.
  last_award INTEGER NOT NULL DEFAULT 0,
  last_spin TEXT,
  updated_at INTEGER NOT NULL
);

-- Every spin that won. A spin that found the pot empty or its network over the
-- daily cap is removed in the same transaction, so it costs nothing.
CREATE TABLE jackpot_spin (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  pot_id TEXT NOT NULL,
  channel TEXT NOT NULL CHECK (channel IN ('web', 'cli')),
  -- The CLI connection (agt_...) for channel cli.
  connection_id TEXT,
  status TEXT NOT NULL CHECK (status IN ('pending', 'won')),
  prize INTEGER NOT NULL,
  awarded INTEGER NOT NULL DEFAULT 0,
  -- Keyed hash of the caller's IP address; the address itself is not stored.
  ip_hash TEXT NOT NULL,
  -- UTC day number (Unix ms / 86,400,000), for the per-address cap.
  day INTEGER NOT NULL,
  -- Shown in the public list of wins, as a•••@g•••.
  winner TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  granted_at INTEGER
);
CREATE INDEX jackpot_spin_ip_day ON jackpot_spin(ip_hash, day);
CREATE INDEX jackpot_spin_created ON jackpot_spin(created_at);
CREATE INDEX jackpot_spin_account_time ON jackpot_spin(account_id, created_at);
