-- Plan changes on the one Polar subscription an account has (ADR-049). Written
-- only by the billing Worker.
--
-- An upgrade row is written before the Polar update (status `requested`), so the
-- webhook that confirms the prorated payment always finds it; `applied` once the
-- extra credits are granted, `mismatch` when the charge was not the quote. A
-- downgrade is `scheduled` until the cycle order on the new product applies it,
-- or `canceled` when the person or Polar drops it.
CREATE TABLE plan_change (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('upgrade', 'downgrade')),
  status TEXT NOT NULL CHECK (status IN ('requested', 'applied', 'mismatch', 'failed', 'scheduled', 'canceled')),
  from_plan TEXT NOT NULL,
  from_billing TEXT NOT NULL CHECK (from_billing IN ('month', 'year')),
  to_plan TEXT NOT NULL,
  to_billing TEXT NOT NULL CHECK (to_billing IN ('month', 'year')),
  provider TEXT NOT NULL,
  provider_sub TEXT,
  -- Polar's billing period when the change was asked for (ms).
  period_start INTEGER NOT NULL,
  period_end INTEGER NOT NULL,
  -- The account's credit month at that time (ms); a yearly plan's extra credits use it.
  credit_start INTEGER NOT NULL,
  credit_end INTEGER NOT NULL,
  -- Downgrade: when Polar applies it.
  applies_at INTEGER,
  -- Upgrade: our quote at request time (cents, millicredits).
  quoted_cents INTEGER,
  quoted_credits INTEGER,
  -- Upgrade: the order that paid it, once confirmed.
  order_id TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX plan_change_account ON plan_change(account_id, status, created_at, id);

-- Polar's order id for every order we granted, so a dispute (which names only
-- Polar's order) finds our order.
CREATE TABLE provider_order (
  provider_order TEXT PRIMARY KEY,
  order_id TEXT NOT NULL,
  account_id TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

-- Disputes (chargebacks). While open, the order's credits are frozen: taken
-- from the balance (never below zero) and given back if the dispute is won.
CREATE TABLE dispute (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  order_id TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('open', 'won', 'lost', 'prevented')),
  bucket TEXT NOT NULL,
  -- Millicredits actually taken by the freeze, given back on a win.
  frozen INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
