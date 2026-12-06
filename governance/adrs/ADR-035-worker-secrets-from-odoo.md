# ADR-035 · Worker secrets managed from Odoo through the Cloudflare API

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-023](ADR-023-admin-on-odoo.md) (admin on Odoo), [ADR-006](ADR-006-non-custodial-no-private-keys.md) (no keys in logs), [ADR-033](ADR-033-own-edge-security-layer.md) (admin token on the security Worker)

## Context
On 2026-12-06 the founder asked for an Odoo addon to manage Worker secrets with a Cloudflare API token, so the founder can set them in Odoo ("build odoo addon để anh manage secrets bằng cloudflare api keys … anh sẽ sửa trên odoo luôn").

Until then secrets were set by `scripts/deploy.ts` from `.deploy/secrets.json` on one machine, or by hand with `wrangler secret put`. On 2026-12-06 `SNAPFZZ_ADMIN_TOKEN` was missing on the security and feedback Workers: `deploy/production.json` lists it under `provided` there, which deploy only reports. `.deploy/secrets.json` on the working machine held 2 of 6 platform secrets, and Cloudflare never returns a value.

The Cloudflare API (MEM-032) lists secret names per Worker, sets one secret with `PUT …/workers/scripts/{script}/secrets`, and removes one with `DELETE`. Each change creates a new Worker version. It needs the account permission Workers Scripts Write.

## Decision
1. **A new addon `snapfzz_secrets`** in `packages/admin/addons`, depending on `snapfzz_admin`. Menu Snapfzz → Secrets, for Settings administrators (`base.group_system`) only: Workers, Secrets, Change log.
2. **What each Worker needs comes from `deploy/production.json`.** `packages/admin/scripts/export-workers.ts` writes `data/workers.json` (`bun run workers:build`; CI runs `workers:check`). For each Worker it lists `platform` secrets (`secrets`) and `provided` secrets (`provided` and `from_env` keys).
3. **Check Cloudflare** reads every Worker's secret names and marks each one as Set, Missing, or Not in config.
4. **Set a secret** puts one value on every Worker that lists that name, so shared secrets never drift apart. The rules live in `lib/policy.py`:
   - Platform secrets and `ODOO_WEBHOOK_SECRET` may be generated (32 random bytes, base64url, as deploy does). Provider secrets (Google, Apple, X, Polar, Resend) must be pasted.
   - `KEY_PEPPER` is refused once any Worker has it, because API key hashes depend on it.
   - Setting `SNAPFZZ_ADMIN_TOKEN` or `ODOO_WEBHOOK_SECRET` also updates Odoo's copy (`snapfzz.admin_token`, `snapfzz.webhook_secret`) in the same step.
   - The form shows what changes for users (for example, `SESSION_SECRET` signs everyone out).
5. **Values are never kept or shown.**
   - A generated value exists only in memory while it is sent.
   - An entered value is cleared from the form right after it is sent, and the form records expire after 15 minutes.
   - Errors carry Cloudflare's message only. The change log records who changed which secret on which Workers, and the outcome.
6. **Remove** is allowed only for a secret that `deploy/production.json` no longer lists.
7. **Credentials:** `SNAPFZZ_CF_API_TOKEN` and `SNAPFZZ_CF_ACCOUNT_ID` on the Odoo container win over the System Parameters `snapfzz.cloudflare_api_token` and `snapfzz.cloudflare_account_id`. The token is scoped to Workers Scripts Write on the one account.

## Consequences
- The founder sets and rotates secrets in Odoo without a terminal, and sees missing secrets at a glance.
- Odoo holds a token that can change every Worker. Keep it scoped to Workers Scripts Write, prefer the environment variable over the database, and limit Settings access.
- A change is not atomic across Workers. A partial failure is logged as "Partly done", and setting the secret again brings every Worker to one value.
- `.deploy/secrets.json` goes stale for any secret rotated in Odoo. Deploy uses the file only for a Worker that lacks a secret. When a new Worker needs a shared secret, set that secret again from Odoo so every Worker gets one value.
- An entered value reaches the database as a form row for a moment, because Odoo saves a form before it runs the button. It is blanked as soon as it is sent and the row expires within 15 minutes.
