# ADR-052 · Uptime by UptimeRobot

- Status: Accepted
- Date: 2026-12-07
- Decided by: founder ([DEC-074](../decisions/DEC-074-uptime-by-uptimerobot-status-probe-removed.md))
- Supersedes: ADR-030
- Depends on: ADR-002, ADR-019, ADR-033, ADR-037, MEM-056

## Context
ADR-030 built an uptime probe on a Durable Object alarm. Once a minute it fetched seven public URLs, two of them server-rendered pages of the web app (`snapfzz.com/` and `platform.snapfzz.com/signin`). On the Workers Free plan (10 ms CPU per request), 1,638 of 20,893 `snapfzz-web-web` requests in 7 days ended `exceededResources`, and every one of a sample of 100 came from `snapfzz-status-probe/1` (DEC-074). The probe used up the web Worker's CPU budget and then counted the failures as outages.

## Decision
1. **External checks.** UptimeRobot runs 8 HTTP monitors every 5 minutes: `/health` on `api`, `auth`, `billing`, `usage` and `mcp.snapfzz.com`, `containers.snapfzz.com/engine/health`, and `robots.txt` on `snapfzz.com` and `platform.snapfzz.com`. No monitor loads a server-rendered page (MEM-056). The monitors live in the UptimeRobot account, not in the repo.
2. **Public page.** https://stats.uptimerobot.com/xfs3ddVM46. Each consumer has one constant for it: `STATUS_URL` in `packages/web/lib/site.ts`, `STATUS` in `packages/docs/generator/src/llms.rs`, `STATUS_PAGE` in `packages/cli/src/config.ts`.
3. **Links.** Every link opens in a new tab with `rel="noopener"`:
   - the site footer (marketing pages on both hosts) and the console sidebar (Resources);
   - the docs menu (Resources) and the errors page, next to the retry rule;
   - `llms.txt` and `llms-full.txt`: a Docs entry and a sentence in the Errors rule;
   - the home FAQ names the page.
4. **`/status`** is a permanent redirect (308) in `next.config.ts` `redirects()`.
5. **`snapfzz status`** stays and prints the page, `{"status_page": "<url>"}` with `--json`. Its JSON changed shape, so the command is 2.0.0 (ADR-037). It makes no request.
6. **Removed:**
   - `packages/status` and `snapfzz-status-core` from the Cargo workspace;
   - the Worker `snapfzz-status-probe`, D1 `snapfzz-status` and the web var `SNAPFZZ_STATUS_ORIGIN` from `deploy/production.json` and the dev stack;
   - the `warm` step of `scripts/deploy.ts` (only the probe used it);
   - `snapfzz-status` from `scripts/d1-databases.ts`: no domain has its own database now, so `deploy migrate` and the dev stack apply every migration to `snapfzz-core`;
   - `Surface::Status` from `snapfzz-security-core` (the Odoo selection keeps `status` for events recorded before);
   - the probe from the Odoo secrets manifest.
   The shared KV `snapfzz-keys` and the service `snapfzz-security-security` stay. Migration numbers 0500–0599 are retired.

## Consequences
- The web Worker no longer renders a page a minute for ourselves; its CPU budget goes to visitors.
- Checks come from UptimeRobot's network, so they also catch problems between the internet and Cloudflare that the same-zone probe could not see. They are 5 minutes apart instead of 1.
- The `/health` routes answer from the Worker itself and touch no binding, so a monitor shows that the Worker and its domain answer, not that D1, KV or a chain call works.
- The page and its data belong to UptimeRobot; there is no uptime JSON of our own and no landing strip.
- After the merge these Cloudflare resources are unreferenced and can be deleted: the Worker `snapfzz-status-probe` with its custom domain `status.snapfzz.com` and Durable Object namespace, and D1 `snapfzz-status`.
