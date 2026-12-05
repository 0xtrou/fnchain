# MEM-020 · Moving a Durable Object class between Workers, and deploy secrets

- Date: 2026-12-05.
- Source: the ADR-028 move of `AccountDO` from `snapfzz-billing-billing` to `snapfzz-billing-account` in production (wrangler 4.171), after a rehearsal on throwaway Workers in the same account. Cloudflare docs: Durable Objects migrations reference.
- Related: ADR-028, DEC-040, MEM-018, `scripts/deploy.ts`.

- **A class moves with the `exports` field, not `transferred_classes`.** The current docs describe four deploys:
  1. the source switches its `[[migrations]]` to `[exports.Class] type = "durable-object", storage = "sqlite"`;
  2. the target deploys `state = "expecting-transfer"`, `transfer_from = "<source>"`, with no binding to the class;
  3. the source deploys `state = "transferred"`, `transferred_to = "<target>"`, binding the class by `script_name`; this commits the transfer;
  4. the target deploys a live entry.
  A Worker deployed with `exports` can never go back to `migrations`, and `exports` and `migrations` cannot be mixed for Durable Objects. ADR-028 named `transferred_classes`; the `exports` flow is what was used.
- **The transfer keeps the namespace.** Production kept namespace id `8ce5372e…`; it now belongs to `snapfzz-billing-account`. In the rehearsal every object kept its id and SQLite rows.
- **No downtime.** Callers still binding `script_name = "<source>"` keep working after the commit, because Cloudflare routes them to the new owner. An object that is already running finishes in the old code for up to about a minute, then runs in the target's code. The source may drop the class from its code in the same deploy as the tombstone.
- **The namespace API does not show a pending transfer**; only the deploy output says "Transfer pending" and "Transferred (committed)". `scripts/deploy.ts` hides wrangler output, so check the namespace's `script` with `GET /accounts/{id}/workers/durable_objects/namespaces`.
- **A lost `.deploy/secrets.json` was refilled with new random values** by the next deploy, which no longer matched the Workers' secrets. Nothing was overwritten, because a secret is set only on a Worker that lacks it, but a new Worker would have received a wrong `INTERNAL_SECRET`. `scripts/deploy.ts` now generates a platform secret only while no Worker has it, and `bun scripts/deploy.ts rotate INTERNAL_SECRET` sets a new value everywhere. It took 14 s on 2026-12-05; internal calls may fail during that window, and pay links signed before it stop working. `SESSION_SECRET`, `FEEDBACK_SECRET` and `SNAPFZZ_ADMIN_TOKEN` have no local copy now: a new Worker that needs one must wait for a rotation.
