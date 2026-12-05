# ADR-028 · AccountDO runs in its own Worker

- Status: Accepted
- Date: 2026-12-05

## Context
Every API call reserves and settles credits in `AccountDO`, the per-account Durable Object. The class is exported by the billing Worker, `snapfzz-billing-billing`, together with checkout, Polar and Odoo webhooks, pay links, draws and the cron. A bad billing deploy, a crash in a webhook path, or a dependency the billing Worker pulls in can stop every API call, because the gateway cannot reserve. The performance review (finding F-A1 in `governance/product/design/performance-and-indexes.md`) rated this High. The founder accepted the recommendation on 2026-12-05 ([DEC-040](../decisions/DEC-040-review-follow-ups.md)).

## Decision
1. **New Worker `snapfzz-billing-account`** (`packages/billing/workers/account`). It holds only the `AccountDO` class and a `fetch` that answers `/health`. It has no routes, no cron and no secrets beyond what the object itself needs.
2. **The class moves with its data.** The new Worker's first migration uses Cloudflare's `transferred_classes` (from `AccountDO` in `snapfzz-billing-billing`), so every existing object keeps its SQLite storage and id. The billing Worker then binds the class with `script_name = "snapfzz-billing-account"`, as the gateway does.
3. **Logic stays in `snapfzz-billing-core`.** The object stays a thin shell around pure core code, so the move changes where it runs, not what it does.
4. **Deploy order:** the account Worker first (transfer), then billing and gateway with their new bindings, in one `scripts/deploy.ts` run. `deploy/production.json` lists the account Worker before billing.

## Consequences
- Billing deploys no longer touch the object every API call depends on. The account Worker changes only when the ledger logic changes.
- One more Worker to deploy and watch. The account Worker has no public route.
- A transfer runs once and cannot be undone by redeploying the old Worker, so it is tested with `wrangler dev` and on a throwaway account before production.
