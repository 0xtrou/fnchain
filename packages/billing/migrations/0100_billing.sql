-- Billing tables in D1 CORE (ADR-016). Written only by the billing Worker.
-- Times are Unix milliseconds. Money is integer USD cents; credits are integers.

-- One subscription per account. The credit period is always a month (a yearly
-- plan is paid once and still gets a grant every month); paid_until is the
-- end of what has been paid for.
CREATE TABLE subscription (
  account_id TEXT PRIMARY KEY,
  plan_id TEXT NOT NULL,
  billing TEXT NOT NULL CHECK (billing IN ('month', 'year')),
  status TEXT NOT NULL CHECK (status IN ('active', 'past_due', 'canceled')),
  period_start INTEGER NOT NULL,
  period_end INTEGER NOT NULL,
  paid_until INTEGER NOT NULL,
  cancel_at_period_end INTEGER NOT NULL DEFAULT 0,
  -- Overage credits allowed per period: 0 none, NULL no cap.
  cap_credits INTEGER DEFAULT 0,
  provider TEXT,
  provider_ref TEXT,
  promotion_id TEXT,
  promotion_months_left INTEGER,
  -- A won "next invoice" discount, in basis points, until it is used.
  next_invoice_discount_bps INTEGER NOT NULL DEFAULT 0,
  -- A plan won from a draw, until upgrade_until.
  upgrade_plan_id TEXT,
  upgrade_until INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX subscription_provider ON subscription(provider_ref);
CREATE INDEX subscription_period ON subscription(period_end);

CREATE TABLE billing_order (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('subscription', 'topup')),
  status TEXT NOT NULL CHECK (status IN ('pending', 'paid', 'failed', 'expired')),
  plan_id TEXT,
  billing TEXT,
  credits INTEGER,
  list_usd_cents INTEGER NOT NULL,
  discount_usd_cents INTEGER NOT NULL DEFAULT 0,
  total_usd_cents INTEGER NOT NULL,
  promotion_id TEXT,
  promotion_months INTEGER,
  next_invoice_discount_usd_cents INTEGER NOT NULL DEFAULT 0,
  provider TEXT NOT NULL,
  provider_ref TEXT,
  -- dashboard, pay_link, admin or renewal
  source TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  paid_at INTEGER
);
CREATE INDEX billing_order_account ON billing_order(account_id, created_at);
CREATE INDEX billing_order_updated ON billing_order(updated_at, id);
CREATE UNIQUE INDEX billing_order_provider ON billing_order(provider, provider_ref) WHERE provider_ref IS NOT NULL;

CREATE TABLE invoice (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  order_id TEXT,
  -- subscription, renewal, topup or overage
  kind TEXT NOT NULL,
  amount_usd_cents INTEGER NOT NULL,
  discount_usd_cents INTEGER NOT NULL DEFAULT 0,
  -- A won discount the provider could not apply to its own charge; owed back.
  refund_due_usd_cents INTEGER NOT NULL DEFAULT 0,
  overage_credits INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL CHECK (status IN ('paid', 'due', 'void')),
  period_start INTEGER,
  period_end INTEGER,
  created_at INTEGER NOT NULL
);
CREATE INDEX invoice_account ON invoice(account_id, created_at);

-- The credit ledger (ADR-016). Every change to a balance has one row with a
-- unique ref, so a retry never counts twice. Usage rows are one per account,
-- mode and hour, written by the AccountDO's alarm.
CREATE TABLE credit_ledger (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id TEXT NOT NULL,
  mode TEXT NOT NULL DEFAULT 'live' CHECK (mode IN ('live', 'test')),
  delta INTEGER NOT NULL,
  bucket TEXT,
  reason TEXT NOT NULL CHECK (reason IN ('grant', 'renewal', 'usage', 'gacha', 'refund', 'topup', 'overage', 'admin', 'expiry')),
  calls INTEGER NOT NULL DEFAULT 0,
  ref TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX credit_ledger_ref ON credit_ledger(account_id, ref);
CREATE INDEX credit_ledger_account_time ON credit_ledger(account_id, created_at);

-- Provider webhooks already handled. The provider's event id makes delivery idempotent.
CREATE TABLE webhook_event (
  id TEXT PRIMARY KEY,
  provider TEXT NOT NULL,
  type TEXT NOT NULL,
  received_at INTEGER NOT NULL
);

CREATE TABLE benefit_state (
  account_id TEXT PRIMARY KEY,
  selected TEXT NOT NULL DEFAULT '[]',
  -- period_start of the period in which the picks were changed
  changed_period INTEGER,
  -- slots won from draws for the current period
  extra_slots INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);

CREATE TABLE benefit_trial (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  benefit_id TEXT NOT NULL,
  until INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX benefit_trial_account ON benefit_trial(account_id, until);

-- Free calls won or granted. The AccountDO keeps the live counters.
CREATE TABLE free_grant (
  ref TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  scope TEXT NOT NULL,
  calls INTEGER NOT NULL,
  until INTEGER,
  created_at INTEGER NOT NULL
);
CREATE INDEX free_grant_account ON free_grant(account_id);

CREATE TABLE draw_state (
  account_id TEXT PRIMARY KEY,
  pity INTEGER NOT NULL DEFAULT 0,
  pulls_carried INTEGER NOT NULL DEFAULT 0,
  pulls_current INTEGER NOT NULL DEFAULT 0,
  -- best rarity rank dropped this period, NULL if none yet
  period_best INTEGER,
  version INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);

CREATE TABLE draw (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  period_start INTEGER,
  rarity TEXT NOT NULL,
  reward_id TEXT NOT NULL,
  pity_before INTEGER NOT NULL,
  pity_after INTEGER NOT NULL,
  guaranteed INTEGER NOT NULL DEFAULT 0,
  -- Reward effects applied (0 until they are; a sweep retries the rest).
  applied INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE INDEX draw_account ON draw(account_id, created_at);

-- Events for the Odoo admin app (console-api.md §7), delivered with retries.
CREATE TABLE admin_outbox (
  id TEXT PRIMARY KEY,
  body TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_at INTEGER NOT NULL,
  delivered_at INTEGER,
  created_at INTEGER NOT NULL
);
CREATE INDEX admin_outbox_due ON admin_outbox(delivered_at, next_attempt_at);
