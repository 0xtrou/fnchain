# DEC-044 · A public uptime page with measured data

- Status: Superseded by DEC-074
- Date: 2026-12-05
- Decided by: founder ("làm cho anh 1 trang uptime luôn nhé, lấy chính xác dữ liệu luôn em nhé", "và đưa nó lên landing page luôn")
- Supersedes: none
- Depends on: DEC-035, DEC-037

## Decision
- Snapfzz has a public status page at `snapfzz.com/status`, and the landing page shows a short uptime strip that links to it.
- Every number comes from real checks. Nothing is seeded or estimated, and a period without checks is shown as "No data", never as up.
- How it is built: [ADR-030](../adrs/ADR-030-uptime-probe-and-status-page.md).

## Consequences
- The probe runs on a Durable Object alarm once a minute, so the one-cron rule (DEC-035) stands.
- `status.snapfzz.com` is a new public hostname for the status JSON.
