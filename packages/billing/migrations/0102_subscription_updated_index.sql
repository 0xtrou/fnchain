-- Subscriptions in change order, for the Odoo backfill (`GET /v1/admin/accounts`
-- pages by an (updated_at, account_id) cursor). Written only by the billing Worker.
CREATE INDEX subscription_updated ON subscription(updated_at, account_id);
