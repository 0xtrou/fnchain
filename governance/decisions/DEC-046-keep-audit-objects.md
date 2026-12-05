# DEC-046 · Audit objects are kept, under the account's slug

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("Không được tự xoá, r2 là rẻ rồi, không xoá em nhé. Nhớ slugify theo account id để định danh trên r2 bucket nhé")
- Supersedes: none (narrows DEC-040 to `raw/`)
- Depends on: DEC-040, DEC-045, ADR-031

## Decision
1. **Audit objects are never deleted automatically.** The request and response objects of the audit log (`audit/` in `snapfzz-raw`) have no lifecycle rule. R2 storage is cheap enough to keep them.
2. **The 400-day rule of DEC-040 applies to raw event batches only** (`raw/`). `deploy/production.json` holds it as `r2_expire_prefix`; the bucket-wide rule is removed.
3. **Each account has one folder named by its slug**: the account id in lowercase ASCII letters and digits, every other run of characters a single dash (`acc_9fK2` → `audit/acc-9fk2/…`). `snapfzz_usage_core::audit::account_slug` builds it.

## Consequences
- The Logs page still shows the last 30 days, because the D1 index keeps 30 days. Older objects stay in R2 and can be read by key.
- Storage grows with traffic: at most about 110 KB per request (ADR-031), usually a few KB.
