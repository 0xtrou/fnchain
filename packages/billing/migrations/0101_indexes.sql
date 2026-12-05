-- Index fixes found by `bun scripts/check-sql-plans.ts` (performance-and-indexes.md).
-- Every list query orders by (created_at DESC, id DESC) and had to sort the
-- account's rows in a temp B-tree: the id tie-break was not in the index.
-- Written only by the billing Worker.

CREATE INDEX billing_order_account_time ON billing_order(account_id, created_at, id);
DROP INDEX IF EXISTS billing_order_account;

CREATE INDEX invoice_account_time ON invoice(account_id, created_at, id);
DROP INDEX IF EXISTS invoice_account;

CREATE INDEX draw_account_time ON draw(account_id, created_at, id);
DROP INDEX IF EXISTS draw_account;
-- The sweep that retries draw effects only wants rows not yet applied.
CREATE INDEX draw_unapplied ON draw(account_id, created_at, id) WHERE applied = 0;

-- The ledger list reads `ORDER BY id DESC`; nothing reads it by created_at.
CREATE INDEX credit_ledger_account_id ON credit_ledger(account_id, id);
DROP INDEX IF EXISTS credit_ledger_account_time;

-- Odoo outbox: only undelivered rows, in due order. Delivered rows are
-- cleaned up by billing.cleanup through the second index.
CREATE INDEX admin_outbox_pending ON admin_outbox(next_attempt_at, created_at) WHERE delivered_at IS NULL;
CREATE INDEX admin_outbox_delivered ON admin_outbox(delivered_at) WHERE delivered_at IS NOT NULL;
DROP INDEX IF EXISTS admin_outbox_due;

-- Provider webhook ids older than the provider's retry window. Rows with
-- provider 'internal' are the once-only guards for draw effects and lapses
-- and are never deleted, so they are not in this index.
CREATE INDEX webhook_event_provider_received ON webhook_event(received_at) WHERE provider <> 'internal';
