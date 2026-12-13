# ADR-054 · Self-hosted deploy config, and billing off by default

- Status: Accepted
- Date: 2026-12-13
- Decided by: founder ([DEC-079](../decisions/DEC-079-fnchain-open-source-source-only-mit.md))
- Supersedes: ADR-052 (the public status page becomes a deployment setting)
- Amends: ADR-004 and ADR-015 (plans, credits and metering stay, behind `billing.enabled`), ADR-050 (analytics needs a key from the deploy config)
- Depends on: ADR-002, ADR-005, ADR-019, ADR-034

## Context
Fnchain is source-only (DEC-079): every deployment belongs to whoever runs it. The repository held one production deployment's identity (`deploy/production.json` with resource ids, Polar product ids and a PostHog key; `deploy/sandbox.json`; real hostnames in code), and every API call was metered against credits sold through Polar.

## Decision
1. **Deploy config.** All deployment settings live in one JSON file that is never committed. `scripts/deploy-config.ts` resolves it: `--config <path>`, else `FNCHAIN_DEPLOY_CONFIG`, else `deploy/local.json` (gitignored, with `deploy/*.local.json`). `deploy/example.json` is the template, with `<placeholder>` ids and `YOUR_DOMAIN` hosts. `scripts/deploy.ts` stops before building anything while a `YOUR_DOMAIN`, a `<placeholder>` or an empty required origin is left (`configProblems`), and leaves empty optional values (engine host, toolchain, Odoo, status page, analytics, Turnstile, Polar ids) out of the deploy. `scripts/deploy.ts`, `scripts/zone.ts` (the zone name is the config's `zone`), `scripts/polar-setup.ts` and `scripts/copy-log-keys.ts` read it. Tools that only need the shape (the deploy guard test, the Odoo worker list) read `deploy/example.json`. Polar sandbox ids move to `deploy/sandbox.local.json` (gitignored).
2. **Billing flag.** `billing.enabled` (default false) reaches every Worker as `BILLING_ENABLED` (`"1"` or `"0"`) and the web build as `NEXT_PUBLIC_FNCHAIN_BILLING`.
   - With billing off, the AccountDO reserves with `Account::reserve_unmetered`: no tier check, 0 credits, nothing held. The gateway flow, the reservation, the commit and the one raw event per call are unchanged, so usage and logs still work and a call is free.
   - The billing Worker refuses the routes that take money or hand out credits (`POST /v1/billing/*`, `/v1/benefits`, `/v1/draws/*`, `/v1/jackpot/spin`, `/v1/pay/{token}/checkout`, `/v1/webhooks/polar`, `/v1/admin/payment-links`) with the new code `billing.disabled` (403). Reads such as `GET /v1/pricing` still answer.
   - The web hides pricing, the sale banner, the jackpot, the console's Billing group and the home pricing section; `/pricing`, `/jackpot`, `/app/billing`, `/app/benefits`, `/app/draws`, `/pay/{token}` and the mock checkout answer 404; the sitemaps leave them out.
3. **Hosts are configuration.** The web reads `NEXT_PUBLIC_FNCHAIN_SITE_URL`, `_PLATFORM_URL`, `_API_URL`, `_MCP_URL` and `_STATUS_URL` at build time (`packages/web/lib/site.ts`); the CLI reads `FNCHAIN_*_ORIGIN`, `FNCHAIN_MCP_URL` and `FNCHAIN_STATUS_URL` and treats the site's domain as its own. The repository names no host (DEC-079, founder 2026-12-13: no `example.com` anywhere). Unset, the web and the CLI use the local stack (`localhost` and `127.0.0.1`). Error `docs` links are relative (`/docs/errors/<code>`); `llms.txt` uses relative paths for site pages and `$FNCHAIN_API_ORIGIN` and `$FNCHAIN_MCP_URL` for the API and MCP origins; OpenAPI `servers` is `/`. Tests use `localhost` and `127.0.0.1` (and reserved `.invalid` or `.test` names where a public-looking or refused host is the point of the test). The local stack's Turnstile check accepts any hostname with `TURNSTILE_HOSTNAMES = *`, which the deploy guard refuses.
4. **Status page.** Optional: empty by default, then no Status link, no `/status` redirect, and `fnchain status` prints `{"status_page": null}`.
5. **Analytics.** Off unless the deploy config sets `NEXT_PUBLIC_POSTHOG_KEY` (unchanged behaviour of ADR-050, no key in the repository).
6. **Rendered images and documents** carry the Fnchain mark and, on the right of the footer, "open source · self-hosted" instead of a site address; PDF pages print "Page n of N". The use notice (ADR-043) is unchanged.

## Consequences
- A fresh deployment on Workers Free is free and unmetered with no payment provider. Workers Free limits apply (MEM-065): the image and document APIs need the VPS engine host or Workers Paid.
- The rest of the commercial surface stays reachable through the API with billing off only where it is read-only; turning billing on needs the operator's own Polar organization.
- Follow-ups: the identity Worker's free credit grants still run with billing off (harmless, unused); the commercial web pages and API routes that only read (pricing, billing state) are not removed, only hidden or answered as before.
