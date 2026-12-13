# fnchain_secrets

See and set the secrets of every Fnchain Worker from Odoo, through the Cloudflare API ([ADR-035](../../../../governance/adrs/ADR-035-worker-secrets-from-odoo.md)). Menu: Fnchain → Secrets. Only Settings administrators see it.

## Set up
1. In Cloudflare, create an API token with the account permission **Workers Scripts Write** on the Fnchain account and nothing else.
2. Give Odoo the token and the account ID:
   - preferred: `FNCHAIN_CF_API_TOKEN` and `FNCHAIN_CF_ACCOUNT_ID` on the Odoo container;
   - or the System Parameters `fnchain.cloudflare_api_token` and `fnchain.cloudflare_account_id`.
3. Install or upgrade: `odoo -d <db> -u fnchain_secrets --stop-after-init` (or `-i` the first time).
4. Open Fnchain → Secrets → Workers and choose **Check Cloudflare**.

## Use
- **Workers:** each Worker with how many secrets are set, missing, or not in the config. Open one to set or remove a secret.
- **Secrets:** every secret on every Worker, grouped by name. Filter by Missing.
- **Set a secret:** choose the name. Platform secrets can be generated; provider secrets (Google, Apple, X, Polar, Resend) are pasted. The value goes to every Worker that uses it. `FNCHAIN_ADMIN_TOKEN` and `ODOO_WEBHOOK_SECRET` also update Odoo's own copy.
- **Change log:** who changed which secret, on which Workers, and whether it worked. Values are never stored.

## Rules
- The list of Workers and secrets is `data/workers.json`, generated from `the deploy config (deploy/example.json)` by `bun run workers:build` (CI: `workers:check`). Do not edit it.
- `KEY_PEPPER` cannot be replaced once set: API keys are hashed with it.
- Only a secret that the config no longer lists can be removed.
- A secret rotated here makes `.deploy/secrets.json` stale for that name. When a new Worker needs a shared secret, set it again here.

## Tests
- `python3 addons/fnchain_secrets/tests/test_secrets_lib.py`: policy and Cloudflare client, no Odoo needed.
- `odoo -d <db> -u fnchain_secrets --test-enable --test-tags=/fnchain_secrets --stop-after-init`: the Odoo flow against an in-memory Cloudflare. Ran green on Odoo 19.0 on 2026-12-06.
