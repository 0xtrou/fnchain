# DEC-040 · Follow-ups from the performance and index review

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("ok làm theo đề xuất của em cả 3 nhé")
- Supersedes: none
- Depends on: DEC-035, ADR-015, ADR-016, `governance/product/design/performance-and-indexes.md`

## Decision
1. **AccountDO moves into its own Worker** (`snapfzz-billing-account`), as [ADR-028](../adrs/ADR-028-account-do-in-its-own-worker.md) describes.
2. **The API key cache TTL stays at 300 seconds** (`KEY_CACHE_TTL_S`). A suspended account or revoked key stops working within 5 minutes. On Workers Free (1,000 KV writes a day), this is the limit to revisit when traffic grows.
3. **Raw events in R2 are kept for 400 days.** The bucket `snapfzz-raw` has a lifecycle rule that deletes objects 400 days after they are written, so a full year plus a month of slack is kept for invoices and disputes. `deploy/production.json` holds the value (`r2_expire_days`), and `scripts/deploy.ts` applies it (`bun scripts/deploy.ts storage`).

## Consequences
- Usage older than 400 days survives only as the D1 aggregates (`usage_minute`, kept 100 days) and billing records, not as raw events.
