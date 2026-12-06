# Odoo admin on Cloudflare: Containers design

- Status: Research and design. Nothing deployed, no production call made.
- Date: 2026-12-06. Sources were read on this date unless a line says otherwise.
- Relates to: [ADR-002](../../adrs/ADR-002-cloudflare-primary-platform.md), [ADR-023](../../adrs/ADR-023-admin-on-odoo.md), [ADR-024](../../adrs/ADR-024-sales-in-odoo-prices-stay-in-config.md), [DEC-031](../../decisions/DEC-031-odoo-stays-on-the-vps.md), [MEM-016](../../memory/MEM-016-odoo-on-cloudflare.md), [MEM-029](../../memory/MEM-029-odoo-on-cloudflare-containers.md).
- Scope: `packages/admin` (Odoo 19 Community and the `snapfzz_admin` addon family) and how the platform Workers talk to it.

Marks used below: **[Verified]** was read in the docs on 2026-12-06. **[Not stated]** the docs pages checked do not say. **[Estimate]** our own arithmetic or judgment, not measured.

## 1. Recommendation

**Keep Odoo on the VPS behind Cloudflare Tunnel and Access (DEC-031) for production. Treat Containers as a pilot, not as the move.**

Why, in short:

1. Odoo fits in a Container on paper: 4 to 6 GiB instances exist, outbound TCP is open with `enableInternet: true`, and the OCA S3 filestore module has a 19.0 release. So it is possible.
2. It is a worse deal today. It needs an external Postgres that Hyperdrive cannot serve to Odoo, an always-on instance, a filestore moved to R2, and a beta scheduling policy. It costs about USD 55 to 70 a month against a VPS the founder already pays for.
3. Odoo.sh is not an option. It requires an Enterprise subscription; we run Community (see section 7).
4. The only gain of Containers is "everything on Cloudflare". That is a preference in ADR-002, not a product need. The admin is internal and has no customer traffic.

If the founder wants Odoo on Cloudflare anyway, section 6 is a plan we can run in about 3 to 4 working days on a staging database, with explicit go/no-go checks in section 6.6. The database moves last, so a failed pilot costs nothing in production.

The decision belongs to the founder. A "yes, move" needs a new DEC that supersedes DEC-031, plus an ADR for the front Worker and the Postgres choice.

## 2. What Containers give, and what they do not

All numbers [Verified] 2026-12-06 from the pages in section 12 unless marked.

| Question | Answer |
|---|---|
| Instance sizes | lite 1/16 vCPU 256 MiB 2 GB; basic 1/4 vCPU 1 GiB 4 GB; standard-1 1/2 vCPU 4 GiB 8 GB; standard-2 1 vCPU 6 GiB 12 GB; standard-3 2 vCPU 8 GiB 16 GB; standard-4 4 vCPU 12 GiB 20 GB. Account defaults can be raised on request |
| Image size | Equal to the instance disk. 50 GB of image storage per account |
| Disk | Ephemeral. After a sleep or restart the next start uses a fresh disk from the image |
| Cold start | "Often in the 1-3 second range" for the container. Odoo's own boot (loading modules) comes on top: about 20 to 60 seconds [Estimate] |
| Idle sleep | `setInactivityTimeout(ms)`, maximum 6 hours. Without it the container stops shortly after its Durable Object goes inactive |
| Run time | No fixed maximum, but "Cloudflare does not guarantee that any container instance will run for a set period". Host restarts happen irregularly; a `SIGTERM` can come first, with no fixed grace period |
| Max instances | `max_instances` exists only on the `default` scheduling policy, which the docs now mark deprecated. The `durable_object` policy (beta) has no `max_instances`; running instances count against account limits |
| Fronting | A container is reachable only through its Durable Object (`ctx.container`). A Worker routes to the DO by name; one named DO gives one instance |
| Placement | "A container may start in a different location than its Durable Object" |
| Snapshots | Public beta, `durable_object` policy only. Capture the whole filesystem (not memory, not processes). Tied to the image version. 30-day TTL refreshed on restore. No list or delete API. Maximum 20 GB |
| Outbound TCP | With `enableInternet: true` (the default), non-HTTP traffic "reaches the Internet directly, including connections on other ports". With `false`, it is denied. Only HTTP and HTTPS can be intercepted |
| Inbound | HTTP through the DO. Raw inbound TCP to a Worker is in public beta through Spectrum |
| WebSockets | [Not stated] on the Containers pages read. Treat as unproven until tested (section 6.6) |
| Cron | [Not stated]. Odoo's cron runs inside the Odoo process, so the instance must stay awake |
| FUSE | Supported. The docs warn "do not expect native SSD-like performance". Their R2 example mounts with tigrisfs |
| Plan | Workers Paid, USD 5 a month |

Pricing [Verified]: memory USD 0.0000025 per GiB-second, CPU USD 0.000020 per vCPU-second (active use only), disk USD 0.00000007 per GB-second. Included each month: 25 GiB-hours, 375 vCPU-minutes, 200 GB-hours. Egress USD 0.025 per GB in North America and Europe, 1 TB included. Memory and disk bill on the provisioned size while the instance is awake. Durable Object and Worker requests bill separately.

**Consequence for Odoo.** Odoo runs its scheduled actions (our 5-minute feedback sync, 15-minute backfill, daily revenue snapshot, workflow rules) inside its own process. A sleeping instance runs none of them. So the instance has to be always on, which is why section 8 prices it that way.

## 3. Database

Odoo 19 requires PostgreSQL. It has no SQLite or MySQL backend. D1 is SQLite-based and is therefore not usable; Odoo's ORM issues PostgreSQL-specific SQL and connects with psycopg2. (Evidence: Odoo's deployment docs describe PostgreSQL only, and its `db_*` options, such as `db_sslmode`, are PostgreSQL's; the platform's own D1 holds only platform data per ADR-016.)

### 3.1 Hyperdrive does not fit Odoo

- Hyperdrive supports Postgres providers including Neon (Postgres 15.x), Supabase (15.x), Aurora, Timescale, CockroachDB and self-hosted Postgres on the major clouds. Crunchy Data is not named on the page. [Verified]
- The docs describe the connection string as accessible from a Worker through the binding. They do not document connections from outside Workers. [Not stated] A container process (psycopg2) is outside a Worker, so the documented path does not reach it.
- Unsupported on Hyperdrive [Verified]: SQL-level `PREPARE`/`EXECUTE`, session-level advisory locks, `LISTEN` and `NOTIFY`, and any change to per-session state. Odoo's bus (live notifications) uses `LISTEN`/`NOTIFY`, and its connections rely on session state. [Estimate: from Odoo's source as we know it, not re-read today]
- Conclusion: Odoo must connect **directly** from the container to Postgres over TCP with TLS (`db_sslmode = require`). Hyperdrive stays for Workers that read this database, which we do not plan.

### 3.2 Where Postgres lives

| Option | Fit | Cost [Estimate] |
|---|---|---|
| **Neon Launch** (managed, direct connection string) | Best fit. Pay for use; 7 days of history; a pooled and a direct endpoint | About USD 20 a month at 0.25 CU always on plus 5 GB. Odoo's crons poll every minute, so it will not scale to zero |
| Neon Free | Does not fit: 1 GB per project, 5-minute idle suspend, 6-hour history | 0 |
| Supabase | Works the same way; the Pro plan carries daily backups | About USD 25 |
| Crunchy Bridge | Good Postgres, not named by Hyperdrive; not needed since we skip Hyperdrive | From about USD 30 |
| Self-hosted Postgres on the VPS | Keeps the VPS, which defeats the point | Existing |
| Postgres inside the container | Rejected. Ephemeral disk; a restart loses the database. FUSE mounts corrupt databases (MEM-013) | n/a |

Neon prices read on 2026-12-06: Launch USD 0.106 per CU-hour, USD 0.35 per GB-month, 7 days of history, 500 GB egress per project. Pick **Neon Launch**, region near the Container's likely region (Odoo issues many small queries; round trip time matters more than bandwidth). Odoo latency to a remote Postgres is the main performance risk: measure page load in the pilot.

Use Odoo's `db_host`, `db_port`, `db_user`, `db_password`, `db_sslmode`, and `db_maxconn` (set it below the plan's connection limit). Use the **direct** endpoint, not the transaction pooler, because Odoo needs session features.

## 4. Filestore (attachments)

Odoo stores attachments as files under `data_dir/filestore/<db>`. On an ephemeral disk they vanish on restart.

- **Use OCA `fs_attachment` + `fs_attachment_s3` + `fs_storage` pointed at R2.** On OCA/storage branch 19.0 (read 2026-12-06): `fs_attachment` 19.0.1.1.9, `fs_attachment_s3` 19.0.1.2.1, `fs_storage` 19.0.1.1.3, and the `*_environment` variants. PyPI shows `odoo-addon-fs-attachment-s3` 19.0.1.2.0 dated 2026-03-18. [Verified]
- The old `attachment_s3` (Camptocamp) has no Odoo 19 version; `storage_backend` and `storage_backend_s3` are unported on 18.0 only. Do not use them. [Verified]
- R2 is S3-compatible. The endpoint is `https://<account>.r2.cloudflarestorage.com`, region `auto`. Create a bucket `snapfzz-odoo-filestore` and an R2 token scoped to it. Whether the module works against R2 without changes is [Not stated] by its docs; test uploads, downloads of large files and X-Accel handling in the pilot.
- Set the storage to be the default for new attachments and migrate existing ones with the module's job (`fs_attachment` ships a migration helper; check its README for the exact command).
- **Sessions.** Odoo keeps web sessions on disk under `data_dir/sessions`. They are not attachments, so the S3 module does not move them. After a restart every user signs in again. Cloudflare Access already holds the person's identity, so the extra sign-in is a minor cost. Accept it; do not FUSE-mount the sessions directory.
- **A mounted volume** is not offered. Containers have no persistent volume. The docs list FUSE to R2 and snapshots; neither is safe for Postgres, and snapshots hold filesystem only. FUSE for the filestore (tigrisfs) is the fallback if the OCA module fails the pilot: it works for write-once files but is slower and not POSIX.

## 5. Cron, queue jobs, mail, backups, upgrades, secrets

**Cron and queue jobs.** Odoo runs `ir.cron` in the same process (a cron thread when `workers = 0`, cron workers when `workers > 0`). No Cloudflare cron is needed. The instance must stay awake: a DO alarm every minute calls the container's health endpoint, and `setInactivityTimeout` is set to the 6-hour maximum as a safety net. There is no OCA `queue_job` in use today; if added later it also lives in the Odoo process.

**Process model.** The team is small and the agents call `/jsonrpc`. Start with `workers = 0` (threaded) and `max_cron_threads = 1`: one process, no gevent worker, and the websocket is served on 8069 in threaded mode (Odoo's own behavior, [Estimate]; verify). Odoo's guide recommends `workers = (CPU * 2) + 1` and one worker per about 6 concurrent users, with the websocket worker on 8072 only in multi-process mode [Verified]. Move to workers only if load needs it, and then route `/websocket` to 8072 inside the DO.

**Outgoing email.** Resend SMTP: host `smtp.resend.com`, user `resend`, password the API key; ports 465 and 2465 (implicit TLS) or 587, 2587 and 25 (STARTTLS). [Verified] Configure it as an Odoo outgoing mail server (`mail.server`), with the key from the secret, using `updates.snapfzz.com` verified in Resend (DEC-033). Raw SMTP from a container is allowed in principle (outbound TCP is open), but outbound SMTP is often throttled on shared clouds and the docs [do not state] a policy: test port 2465 and 587 in the pilot. Fallback: a small Odoo module that sends through the Resend HTTP API.

**Incoming email (optional).** Only CRM aliases need it. Cloudflare Email Routing can hand a message to an Email Worker, which posts the raw message to Odoo (`mail.thread` `message_process` over JSON-RPC). [Estimate: design only, not tried.] Skip until sales asks for it.

**Backups.** Three things hold state:
1. Postgres: Neon history (7 days on Launch) plus a nightly `pg_dump` written to R2 by a script in the container, run by a DO alarm through `exec`. Keep 30 daily and 12 monthly dumps with an R2 lifecycle rule.
2. Filestore: it is in R2. Turn on a lifecycle rule and write a copy to a second bucket weekly (R2 has no cross-bucket replication switch on the pages read; use a Worker cron with `rclone`-style copy, or accept R2's durability alone).
3. Config: `odoo.conf` is generated from environment at start; nothing to back up.
Test a restore into a scratch Neon branch before trusting this.

**Upgrades (`-u snapfzz_admin`).** On the `durable_object` policy running instances keep their startup image, so we decide when to replace them. Procedure:
1. Build and push the new image; deploy the Worker.
2. Start a second named instance `odoo-migrate` with the new image and entrypoint `odoo -d <db> -u snapfzz_admin,snapfzz_theme,snapfzz_sales_ux,snapfzz_revenue,snapfzz_workflows --stop-after-init`. Wait for `monitor()` to resolve.
3. Stop `odoo` (the old one) and start it on the new image.
Take a Neon branch before step 2 so a failed migration can be abandoned.

**Secrets.** Wrangler secrets on the front Worker; the DO passes them in `start({ env })` (16,000 bytes per variable, 640,000 total [Verified]). The entrypoint writes `odoo.conf` from them. Needed: `ODOO_DB_PASSWORD`, `ODOO_MASTER_PASSWORD`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `RESEND_API_KEY`. The Odoo system parameters (`snapfzz.webhook_secret`, `snapfzz.admin_token`, `snapfzz.admin_api_base`, `snapfzz.feedback_api_base`) live in the Odoo database; a post-start script sets them over JSON-RPC from the same secrets so they are not set by hand. Nothing goes in the image or the repo (ADR-023 rule 5).

## 6. Architecture and deploy plan

### 6.1 Diagram

```mermaid
flowchart LR
  team[Team in a browser] -->|HTTPS| access[Cloudflare Access<br/>admin.snapfzz.com]
  agents[Agents] -->|service token| access
  access --> front[Worker snapfzz-admin-front]
  billing[Worker snapfzz-billing] -->|signed webhook| front
  front -->|DO stub by name 'odoo'| do[Durable Object OdooContainer]
  do -->|ctx.container, port 8069| odoo[Container: Odoo 19 + snapfzz addons]
  odoo -->|TCP 5432, TLS, direct| pg[(Neon Postgres)]
  odoo -->|S3 API| r2[(R2 filestore + dumps)]
  odoo -->|HTTPS + admin token| api[api.snapfzz.com /v1/admin/*]
  odoo -->|SMTP 2465| resend[Resend]
  do -.->|alarm every minute: health ping, nightly dump| odoo
```

### 6.2 Request paths that exist today

- **Platform to Odoo.** `packages/billing/workers/billing/src/odoo.rs` queues events in D1 and posts them to `ODOO_WEBHOOK_URL` with an `X-Snapfzz-Signature` HMAC (`ODOO_WEBHOOK_SECRET`). The deploy file lists the secret but sets no URL, so the sender is off until a URL is set.
- **Odoo to platform.** The addon calls `<snapfzz.admin_api_base>/v1/admin/*` and `<snapfzz.feedback_api_base>/v1/admin/feedback/*` with `Authorization: Bearer <snapfzz.admin_token>` (MEM-025). It mirrors on crons, and every action calls the platform first.
- **Gap found.** `odoo.rs` sends no `CF-Access-Client-Id` or `CF-Access-Client-Secret` headers. The README says the sender must send them when Odoo sits behind Access. With the Container design the better fix is a **service binding**: billing calls `snapfzz-admin-front` directly, with no public hop and no Access service token for the webhook. The HMAC check in Odoo stays. This needs a small change to `odoo.rs` and the billing wrangler config.
- Odoo's outbound calls need no change: the container reaches `api.snapfzz.com` over HTTPS.

### 6.3 Access

Create an Access application for `admin.snapfzz.com` (a Worker custom domain). Policy 1: team emails. Policy 2: Service Auth for agents (the `/jsonrpc` clients). The front Worker also checks the `Cf-Access-Jwt-Assertion` JWT against the Access team keys, so a misconfigured Access policy does not expose Odoo. Block `/web/database/*` at the front Worker, and set `list_db = False` and a strong master password. Access plan limits and prices: not verified today, check before relying on the free plan. [Not stated]

### 6.4 Step-by-step

Each step is reversible until step 9. Run steps 1 to 8 against a **staging** database.

1. **Decision.** Founder says yes. Write DEC (supersedes DEC-031) and an ADR for the front Worker and Postgres. Update `packages/admin/README.md` and `governance/context.md` in the same change.
2. **Postgres.** Create a Neon Launch project (staging). Create the role and database `odoo`. Record the direct connection string as a secret, not in the repo.
3. **R2.** Create `snapfzz-odoo-filestore` and `snapfzz-odoo-backups`, plus an R2 token scoped to them.
4. **Image.** Build the Dockerfile in 6.5: official `odoo:19.0` base, our five addons copied to `/mnt/extra-addons`, OCA `fs_attachment`, `fs_attachment_s3`, `fs_storage` pinned by commit from `OCA/storage` branch 19.0, `boto3`/`fsspec` extras, and an entrypoint that writes `odoo.conf` and starts Odoo. Build for `linux/amd64`. [Estimate: the docs pages read do not state the architecture; confirm with `wrangler containers` docs.]
5. **Front Worker + DO.** Implement `OdooContainer` (6.5). Keep it small. workers-rs supports Containers (MEM-004), so this can be Rust to match ADR-005; the Dockerfile and entrypoint are not Rust or TypeScript, which is the same kind of exception as the Python addon. Record this in the ADR.
6. **Deploy to staging** under `snapfzz-admin-front-staging` on `admin-staging.snapfzz.com`, with Access. `wrangler deploy` builds and pushes the image.
7. **Initialize.** Run the `odoo-migrate` instance with `-i base,contacts,crm,utm,mass_mailing,sale_management,account,snapfzz_admin,snapfzz_theme,snapfzz_sales_ux,snapfzz_revenue,snapfzz_workflows --stop-after-init --without-demo=all`. Run the addon tests there too (`--test-enable --test-tags /snapfzz_revenue,/snapfzz_workflows`, as in the README).
8. **Pilot checks** (6.6). Replay webhook events with a staging secret, run a feedback sync against the **sandbox** platform, restart the container and confirm nothing is lost.
9. **Production cutover** (only if 6.6 passes): stop the VPS Odoo, take a `pg_dump`, restore it into the production Neon database with `pg_restore`, copy the filestore to R2 with the `fs_attachment` migration, deploy the production front Worker, set `ODOO_WEBHOOK_URL` on billing through the service binding, switch DNS from the Tunnel to the Worker. Keep the VPS stack stopped but intact for 14 days as the rollback.
10. **After.** Add the Worker, container and secrets to `deploy/production.json`, update `scripts/deploy.ts`, run `bun run gate`, and write the MEM note for what the pilot measured.

### 6.5 Config sketches

These are sketches from the docs read today. They have not been built or run.

`packages/admin/containers/odoo/wrangler.toml` (the `durable_object` policy, as in the scheduling-policy page):

```toml
name = "snapfzz-admin-front"
main = "src/index.ts"            # or the workers-rs build output
compatibility_date = "2026-12-01"
routes = [{ pattern = "admin.snapfzz.com", custom_domain = true }]

[[durable_objects.bindings]]
name = "ODOO"
class_name = "OdooContainer"

[[migrations]]
tag = "v1"
new_sqlite_classes = ["OdooContainer"]

[[containers]]
class_name = "OdooContainer"
scheduling_policy = "durable_object"

[containers.images.base]
dockerfile = "./Dockerfile"
```

The DO (TypeScript shown for brevity; the same calls exist in workers-rs):

```ts
export class OdooContainer extends DurableObject<Env> {
  async fetch(req: Request): Promise<Response> {
    await this.ensureRunning();
    return this.ctx.container!.getTcpPort(8069).fetch(req);
  }
  private async ensureRunning() {
    const c = this.ctx.container!;
    if (!c.running) {
      c.start({
        image: c.images.base,
        enableInternet: true,           // Postgres, R2, SMTP, the platform API
        env: {
          ODOO_DB_HOST: this.env.ODOO_DB_HOST,
          ODOO_DB_PASSWORD: this.env.ODOO_DB_PASSWORD,
          ODOO_MASTER_PASSWORD: this.env.ODOO_MASTER_PASSWORD,
          R2_ACCESS_KEY_ID: this.env.R2_ACCESS_KEY_ID,
          R2_SECRET_ACCESS_KEY: this.env.R2_SECRET_ACCESS_KEY,
        },
        // instance size is chosen here under this policy, e.g. standard-1 or standard-2
      });
      c.setInactivityTimeout(6 * 60 * 60 * 1000);
      void c.monitor().catch(() => this.ctx.storage.setAlarm(Date.now() + 5_000));
    }
    await this.waitHealthy();             // `running` is true before the process is ready
  }
  async alarm() {                         // every minute: keeps Odoo's cron alive
    await this.ensureRunning();
    await this.ctx.storage.setAlarm(Date.now() + 60_000);
  }
}
```

The `monitor()` promise does not survive a DO restart, so `ensureRunning` re-arms it. The docs name the inactivity setter on `ctx.container`; confirm the exact option names for instance size against the page when building.

`packages/admin/containers/odoo/Dockerfile`:

```dockerfile
FROM odoo:19.0
USER root
RUN pip3 install --no-cache-dir boto3 fsspec s3fs --break-system-packages
# OCA storage 19.0, pinned to a commit
COPY vendor/oca-storage/fs_attachment      /mnt/oca/fs_attachment
COPY vendor/oca-storage/fs_attachment_s3   /mnt/oca/fs_attachment_s3
COPY vendor/oca-storage/fs_storage         /mnt/oca/fs_storage
COPY ../../addons/ /mnt/extra-addons/
COPY entrypoint.sh /entrypoint-snapfzz.sh
RUN chmod +x /entrypoint-snapfzz.sh
USER odoo
EXPOSE 8069
ENTRYPOINT ["/entrypoint-snapfzz.sh"]
```

`entrypoint.sh` (outline): write `/etc/odoo/odoo.conf` from the environment (`db_host`, `db_port = 5432`, `db_sslmode = require`, `db_maxconn = 20`, `proxy_mode = True`, `workers = 0`, `max_cron_threads = 1`, `list_db = False`, `admin_passwd`, `addons_path = /usr/lib/python3/dist-packages/odoo/addons,/mnt/extra-addons,/mnt/oca`, `server_wide_modules = base,web,fs_attachment`), trap `SIGTERM` to stop Odoo cleanly, then `exec odoo`. The vendored OCA copies come from a pinned commit fetched in CI, not committed upstream source (ADR-023 rule 4: upstream is not vendored in the repo; use a build step that downloads at a pinned commit).

Note on `COPY ../../addons/`: Docker cannot copy from outside the build context. Set the build context to `packages/admin` in the real config.

### 6.6 Go or no-go checks for the pilot

Pass all of these before step 9.

| Check | Pass condition |
|---|---|
| WebSocket through DO | The Odoo bus connects through `admin-staging` and a notification appears; or the team accepts no live notifications |
| Cold boot | Instance up and healthy in under 90 seconds from a fresh start |
| Restart safety | Kill the container: Odoo returns, attachments still open, crons resume, no data lost |
| Latency | Opening a sales order and a CRM kanban takes under 2 seconds at the 95th percentile from the team's location |
| Postgres connection | `psycopg2` connects to Neon with `sslmode=require` and runs a 30-minute cron cycle without connection errors |
| Filestore | Upload and download a 50 MB file; list view with images loads |
| SMTP | A test mail leaves through Resend on port 2465 or 587 |
| Platform sync | Webhook events (HMAC valid) create accounts and orders; feedback sync and reply work against the sandbox platform |
| Upgrade | `odoo-migrate` completes `-u` on a copy of the data |
| Restore | A `pg_dump` from R2 restores into a scratch Neon branch and Odoo starts |

## 7. Alternatives compared

| Option | Monthly cost | Effort | Honest notes |
|---|---|---|---|
| **A. VPS + Tunnel + Access (today, DEC-031)** | The VPS the founder already pays for; Tunnel and Access free tiers [Not stated: confirm seat limit] | Done. Compose file, Tunnel and Access written; never tried on a real tunnel | Full disk, local Postgres, simple backups, no third-party database. A single machine: patching, backups and uptime are ours. Not "on Cloudflare" for compute |
| **B. Containers + Neon + R2** (this doc) | About USD 55 (standard-1) to 70 (standard-2) | 3 to 4 working days to a staging pilot, more for cutover | Everything bills to Cloudflare plus Neon. Beta policy, no persistent disk, an always-on instance, an external DB round trip on every query |
| **C. Odoo.sh** | Not available for Community | n/a | Requires an Enterprise subscription (Odoo's hosting page lists Community as self-host only; third-party sources state the rule directly). Enterprise starts around USD 49 per user per month plus worker and storage fees (competitor figures; confirm on odoo.com). Overkill for a Community addon family |
| **D. Small VM (Hetzner/DO) + Tunnel** | About USD 10 to 25 [Estimate] | 1 day | Same as A on a smaller or separate box. Useful only if the current VPS is needed for other work |
| **E. Managed Odoo hosting by a partner** | USD 30 to 100+ [Estimate] | 1 to 2 days | They support Community and add backups; we lose the control the agents need. Not researched in detail |

Compared honestly: B costs the most, has the most moving parts and the least maturity. A is the cheapest and the simplest. B's one real advantage is that deploys, secrets and observability move into the same `scripts/deploy.ts` flow as the Workers.

## 8. Monthly cost estimate for B

All [Estimate]: our arithmetic on the prices read on 2026-12-06, 30 days always on.

| Item | standard-1 (4 GiB) | standard-2 (6 GiB) |
|---|---|---|
| Workers Paid plan | 5.00 | 5.00 |
| Memory (after 25 GiB-hours included) | 25.70 | 38.70 |
| Disk (after 200 GB-hours included) | 1.40 | 2.10 |
| CPU at about 5% busy (after 375 vCPU-minutes included) | 0.85 | 2.15 |
| Durable Object and Worker requests (about 45,000 alarms and some traffic) | under 1.00 | under 1.00 |
| Egress (under 1 TB included) | 0 | 0 |
| Neon Launch (0.25 CU always on, 5 GB) | about 21 | about 21 |
| R2 storage and operations (a few GB) | about 1 | about 1 |
| Resend | within the existing plan | within the existing plan |
| **Total** | **about 55** | **about 70** |

Which size: Odoo with five addons and no demo data idles around 600 MB to 1 GB in threaded mode, and builds assets and runs reports in bursts [Estimate]. **Start on standard-1 and move to standard-2 only if memory limits trigger restarts.** `limit_memory_hard` should stay below the instance memory so Odoo recycles itself instead of the host killing the container.

Compared with A: the VPS is an existing cost, so B adds about USD 55 to 70 a month in new spend.

## 9. Risks

1. **Beta scheduling policy.** The `durable_object` policy and snapshots are beta; `default` (which has `max_instances`) is deprecated. Behavior and billing could change.
2. **Restarts at random.** Cloudflare may stop the instance for host maintenance. Odoo restarts in about a minute; web sessions end; a cron run in progress is cut. Crons in our addons are idempotent by design (mirrors by `updated_since`), but verify.
3. **Database distance.** Every ORM call is a network round trip to Neon. A page can issue dozens of queries. Mitigation: same region as the container, small `db_maxconn`, measure in the pilot. If it fails, the VPS stays.
4. **Hyperdrive cannot help.** The one Cloudflare product built for this, Hyperdrive, is Worker-only and drops `LISTEN`/`NOTIFY` and session state. Direct TCP to a public Postgres is allowed by the docs but not described there as supported, so a platform change could break it. [Not stated]
5. **WebSocket and SMTP through Containers are unproven** on the docs read. Both are checks in 6.6.
6. **Single instance.** One Odoo, one DO. No high availability. Same as the VPS.
7. **Odoo cron needs the process.** If the alarm loop fails the instance can sleep and skip scheduled work. Add a status-probe style check (ADR-030) on `/web/health`.
8. **OCA module on R2 is untested** by us. The fallback is a FUSE mount, which is slower.
9. **Platform gap.** The webhook sender does not send Access headers (6.2). It is a bug today only if Odoo is behind Access and the URL is set; fix it with the service binding.
10. **Cost drift.** Memory is billed on provisioned size while awake. A bigger instance, or a Neon plan that cannot scale to zero, grows the bill without a code change. Set a Neon spend alert.

## 10. Open questions for the founder

1. Is "all on Cloudflare" worth about USD 55 to 70 a month and extra risk for an internal tool, or does DEC-031 stand? Recommendation: DEC-031 stands.
2. If Containers: accept Neon as an external dependency (the only non-Cloudflare store of customer data), or require a Cloudflare-native answer? There is none today for Odoo.
3. Accept a one-minute outage and a re-login when Cloudflare restarts the instance?
4. Is incoming email to Odoo needed (CRM aliases), or only outgoing?
5. May the front Worker be written in Rust (workers-rs supports Containers) with a shell entrypoint and a Dockerfile, as another exception to the stack rule, recorded in an ADR?
6. Who owns the pilot, and is a 3 to 4 day staging spike the right size?

## 11. If the founder chooses A (the VPS), what to do anyway

These are independent of this research and make the existing plan safer:
- Run the Tunnel and Access steps in `packages/admin/README.md` on a real hostname; they are written but never tried.
- Fix the Access headers on the webhook sender (6.2) or use a Cloudflare service binding if Odoo ever moves.
- Add a nightly `pg_dump` to R2 and a restore test. The VPS has no off-site backup in the compose file today.
- Add `admin.snapfzz.com/web/health` to the status probe (internal use only, not the public page).

## 12. Sources (read 2026-12-06)

- Containers limits: <https://developers.cloudflare.com/containers/platform-details/limits/>
- Containers pricing: <https://developers.cloudflare.com/containers/pricing/>
- Containers architecture and lifecycle: <https://developers.cloudflare.com/containers/platform-details/architecture/>
- Containers FAQ: <https://developers.cloudflare.com/containers/faq/>
- Outbound traffic: <https://developers.cloudflare.com/containers/platform-details/outbound-traffic/>
- Durable Object Container API: <https://developers.cloudflare.com/containers/container-package/>
- Snapshots: <https://developers.cloudflare.com/containers/guides/snapshots/>
- Scheduling policy: <https://developers.cloudflare.com/containers/configuration/scheduling-policy/>
- R2 FUSE example: <https://developers.cloudflare.com/containers/examples/r2-fuse-mount/>
- Hyperdrive getting started: <https://developers.cloudflare.com/hyperdrive/get-started/>
- Hyperdrive supported databases and features: <https://developers.cloudflare.com/hyperdrive/reference/supported-databases-and-features/>
- Hyperdrive pricing: <https://developers.cloudflare.com/hyperdrive/platform/pricing/>
- Odoo 19 deployment: <https://www.odoo.com/documentation/19.0/administration/on_premise/deploy.html>
- OCA storage, branch 19.0: <https://github.com/OCA/storage/tree/19.0>
- OCA `fs_attachment_s3` on PyPI: <https://pypi.org/project/odoo-addon-fs-attachment-s3/>
- Neon pricing: <https://neon.com/pricing>
- Resend SMTP: <https://resend.com/docs/send-with-smtp>
- Odoo editions and hosting (Odoo.sh is Enterprise): <https://www.odoo.com/editions>, <https://www.odoo.com/page/hosting-types>; third-party statement: <https://oec.sh/research/the-hidden-odoo-sh-license-an-analysis>

Not read or not stated by the sources: Cloudflare Zero Trust free-plan seat limit, Containers GA status for the `default` policy, WebSocket handling through a container, SMTP egress policy, instance CPU architecture, Neon region list for a given Cloudflare region.
