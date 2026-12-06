# MEM-029 · Odoo on Cloudflare Containers: what the docs say

- Date: 2026-12-06.
- Source: Cloudflare Containers, Hyperdrive and Odoo 19 docs, OCA/storage branch 19.0, Neon and Resend pages, all read on this date. URLs are in [odoo-on-cloudflare.md](../product/design/odoo-on-cloudflare.md) section 12.
- Related: ADR-002, ADR-023, DEC-031, MEM-013, MEM-016.

- **Limits:** instance types lite to standard-4 (up to 4 vCPU, 12 GiB, 20 GB); image size equals instance disk; 50 GB image storage per account; env vars 16,000 bytes each and 640,000 total; 128 outbound-intercept entries; 100 MiB outbound request body through a handler.
- **Disk is ephemeral.** A sleep or restart starts from a fresh disk. Snapshots (public beta) capture the filesystem only, only on the `durable_object` policy, up to 20 GB, 30-day TTL refreshed on restore, no list or delete API.
- **Scheduling policy:** `default` is deprecated and has `max_instances`; `durable_object` is beta, has no `max_instances`, and the image and size are chosen in DO code.
- **Lifecycle:** reachable only through its Durable Object; inactivity timeout up to 6 hours; no fixed maximum run time and no guarantee of one; `SIGTERM` may precede a host stop with no stated grace period; cold start "often 1-3 seconds" before the app's own boot.
- **Outbound TCP:** open with `enableInternet: true` (non-HTTP traffic goes straight out on any port), denied with `false`. Only HTTP(S) can be intercepted. The pages do not mention Postgres, SMTP or a port policy.
- **Not stated on the pages read:** WebSocket through a container, SMTP egress policy, cron, CPU architecture, GA status of the `default` policy.
- **Hyperdrive:** Worker binding only as documented; unsupported are SQL-level `PREPARE`, session advisory locks, `LISTEN`/`NOTIFY` and session-state changes. Odoo's psycopg2 connection and bus cannot rely on it. Connect directly from the container. Free plan: 100,000 queries a day; paid: unlimited, no egress charge.
- **D1 cannot back Odoo:** Odoo supports PostgreSQL only.
- **Filestore:** OCA `fs_attachment` 19.0.1.1.9, `fs_attachment_s3` 19.0.1.2.1, `fs_storage` 19.0.1.1.3 exist on branch 19.0. `attachment_s3`, `storage_backend` and `storage_backend_s3` do not (old or unported). Untested against R2. Sessions live on disk and are not covered.
- **Prices:** Containers as in MEM-016, re-read and unchanged. Neon Launch USD 0.106 per CU-hour, 0.35 per GB-month; Free plan has 1 GB per project and a 5-minute idle suspend. Odoo.sh needs an Enterprise subscription.
- **Result:** Odoo fits technically (standard-1 or standard-2, Neon direct, R2 filestore, always on) at about USD 55 to 70 a month. Recommendation stays DEC-031. Pilot checklist: design doc section 6.6.
