# ADR-030 · Uptime probe and public status page

- Status: Superseded by ADR-052
- Date: 2026-12-05
- Decided by: founder request ([DEC-044](../decisions/DEC-044-public-uptime-page.md)); design by the agent
- Depends on: ADR-002, ADR-015, ADR-016, ADR-019, DEC-035, DEC-037

## Context
The founder asked for a public uptime page with exact data, also shown on the landing page (DEC-044). Nothing measured uptime before. The data must come from real checks only: no seeded history, and no gaps filled in as "up".

Constraints found in the repo and in the Cloudflare docs (MEM-023):
- **One cron trigger** (DEC-035). The account is on Workers Free (5 cron triggers per account, MEM-018), and the only platform cron runs every 15 minutes on `snapfzz-billing-billing`. A 15-minute step is too coarse for uptime.
- **Workers Free:** 100,000 requests a day, 10 ms CPU per invocation. **D1 Free:** 100,000 rows written and 5,000,000 rows read a day per account; index entries and deletes count as writes.
- **Health routes are static.** `/health` on the gateway, identity, billing, usage and MCP Workers answers from the Worker itself and touches no binding. There is no unmetered API call: every `/v1/<api>` call needs a key and reserves credits.

## Decision
1. **New domain `packages/status`** (ADR-019): `core/` (`snapfzz-status-core`, pure), `workers/probe/` (`snapfzz-status-probe`), `migrations/0500_status.sql`.
2. **A Durable Object alarm, not a cron.** `StatusDO` (one object, `main`) sets its next alarm for the start of the next minute before it probes, so a failed run never stops the schedule. Any `GET /v1/status` re-arms a missing alarm, and `scripts/deploy.ts` calls that URL after a deploy (`warm`). This keeps DEC-035 (no `[triggers]` outside billing).
3. **Checks over the public URL**, as a customer reaches it, from Cloudflare's network. Same-zone `fetch` to a Custom Domain is allowed (MEM-023). Components:

   | id | Name | URL | Slow above |
   |---|---|---|---|
   | `website` | Website | `https://snapfzz.com/` | 3 s |
   | `console` | Console | `https://platform.snapfzz.com/signin` | 3 s |
   | `api` | API | `https://api.snapfzz.com/health` | 1.5 s |
   | `mcp` | MCP server | `https://mcp.snapfzz.com/health` | 1.5 s |
   | `signin` | Sign-in | `https://auth.snapfzz.com/health` | 1.5 s |
   | `billing` | Billing | `https://billing.snapfzz.com/health` | 1.5 s |
   | `usage` | Usage | `https://usage.snapfzz.com/health` | 1.5 s |

   No live API call is probed: none can run without a key and credits. The API row shows that the gateway Worker answers on its domain, not that a chain Worker computes.
4. **Rules** (in `core`): a 2xx answer is `up`, or `slow` above the component's limit; anything else, a redirect, or no answer in 10 s is `down`. Two `down` checks in a row open an incident at the first; the first check that is not `down` ends it. Uptime is (up + slow) / checks, rounded down to 3 decimals; a window without checks is `null`. A component is `down` with an open incident, `degraded` when its last check was slow or down, `unknown` when its last check is older than 3 minutes.
5. **Own D1 database `snapfzz-status`** (binding `STATUS`), so the record of an outage does not live in the store that may be failing. `scripts/d1-databases.ts` routes `packages/status/migrations` there in dev and deploy.
   - `status_check`: one row per run (all components as JSON), kept 7 days;
   - `status_hour`, `status_day`: per component, counts by state and a latency histogram (10 ms buckets below 500 ms), rolled up after the hour and the UTC day; hours kept 7 days, days kept;
   - `status_incident`, `status_meta` (`since`: the first stored run).
   7 days of detail is enough to rebuild any hour or day that a failed rollup missed and to look into an incident, and costs about 10,000 rows.
6. **`GET https://status.snapfzz.com/v1/status`**: current state per component, uptime for 24 h / 7 d / 30 d / 90 d with check counts, p50/p95 over 24 h, 90 daily bars (`pct: null` before monitoring started or on days without checks), the 20 latest incidents, `monitoring_since`. `Cache-Control: public, max-age=30`, Cache API per location, `Access-Control-Allow-Origin: *` (public, read-only, no credentials).
7. **Web:** `/status` on `snapfzz.com` and `UptimeStrip` for the landing page, fetched on the server with `revalidate: 60` from `SNAPFZZ_STATUS_ORIGIN`. `SNAPFZZ_MOCK=1` uses generated data marked `mock: true`, which the page labels; production never mocks and shows "Status data is unavailable" when the Worker does not answer.

## Budget (Workers Free and D1 Free, per day)
- **D1 writes:** 1,440 run rows + 1,440 deletes of old runs + 168 hour rows + 168 hour deletes + 7 day rows ≈ 3,250, plus about 6 per incident: about 3% of 100,000.
- **D1 reads:** about 9,000 for the probe; about 900 per uncached `GET /v1/status`. The web reads it at most once a minute per cache, so about 1.3 M in the worst case (26% of 5 M); Cloudflare's cache serves the rest.
- **Worker requests:** 7 probes a minute = 10,080 requests to the probed Workers (about 10% of 100,000), plus 1,440 Durable Object alarms (Durable Objects have their own 100,000).

## Consequences
- Uptime is measured from Cloudflare to Cloudflare. It catches a Worker, route, certificate or D1 failure, not a problem between a customer's network and Cloudflare. The page says how it measures.
- If the probe itself stops, its minutes are missing, not counted as up, and the page turns `unknown` after 3 minutes.
- On Workers Paid the alarm and the reads cost nothing extra worth tracking; on Free the request budget above is the main cost.
- A live API call needs an unmetered synthetic route or a dedicated internal key; that is a separate decision.
