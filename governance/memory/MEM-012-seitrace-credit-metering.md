# MEM-012 · How seitrace-workspace meters API credits

- Date: 2026-12-05.
Prior art for ADR-015. Stack: NestJS + Postgres.
- **Price per call:** `api_resource.credit_unit_cost`, one row per `path` + `method`, set by an admin in the DB.
- **Admission** (`ApiKeyStrategy`): not suspended, `package_expired_at` in the future, `used_credit_unit < total_credit_unit`. It does not check the cost of the call.
- **Recording:** an upstream proxy POSTs each call after the fact to `m2m/:apiKey/activity`.
  - One Postgres row per call, with `credit_unit_cost` set to the resource cost on success and 0 on failure.
  - No idempotency key; the full `log` is stored.
- **Aggregation:** a repeat job every 5 s takes 1,000 unacknowledged rows (ORDER BY `created_at`). In one transaction it adds them to `used_credit_unit`, updates `api_stats` and marks the rows acknowledged.
- **Grants:** buying a package sets `total = credited_unit` and `used = 0`, or adds to `total`. There is no ledger.
- **Weaknesses:**
  - about 200 calls/s, so a backlog builds above that;
  - two workers would double-count;
  - a retried report is charged twice;
  - overspend is bounded only by the backlog, and the clamp at `total` hides it;
  - no audit trail of balance changes.
- **Kept for Gumpbox:**
  - the cost is copied into each event;
  - failed calls cost 0;
  - aggregation runs in batches;
  - per-key stats are a read model.
- Related: ADR-015, ADR-016.
