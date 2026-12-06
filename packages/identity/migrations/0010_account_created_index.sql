-- Accounts in creation order, for the Odoo backfill (`GET /v1/admin/accounts`
-- in billing reads it page by page with an (created_at, id) cursor).
CREATE INDEX account_created ON account(created_at, id);
