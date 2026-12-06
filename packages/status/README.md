# status

Uptime of every user-facing part of Snapfzz, measured once a minute, and the public status view (ADR-030, DEC-044).

- `core/` (`snapfzz-status-core`): the component list, how one check is classified (`up`, `slow`, `down`), latency histograms, hour and day rollups, the incident rule and the view served at `GET /v1/status`. Pure, unit-tested.
- `workers/probe` (`snapfzz-status-probe`, `status.snapfzz.com`, port 8794 in the dev stack):
  - Durable Object `StatusDO`: its alarm checks each component's public URL every minute and stores the run;
  - `GET /v1/status`: the view, cached 30 s, readable from any origin;
  - `POST /internal/run` (signed): one run now.
- `migrations/0500_status.sql`: D1 `snapfzz-status` (binding `STATUS`), not `snapfzz-core`. Tables `status_check` (one row per run, 7 days), `status_hour` (7 days), `status_day`, `status_incident`, `status_meta`.

The web reads the view from `SNAPFZZ_STATUS_ORIGIN`: `/status` and `components/UptimeStrip.tsx`.

Run locally: `bun run dev:stack` starts it with the other Workers; the first `GET http://127.0.0.1:8794/v1/status` arms the alarm. Look at the rows with
`bunx wrangler d1 execute snapfzz-status --local --persist-to .dev-state/persist -c packages/status/workers/probe/wrangler.toml --command "SELECT * FROM status_check"`.
