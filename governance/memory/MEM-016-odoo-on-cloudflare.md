# MEM-016 · Can Odoo run on Cloudflare?

- Date: 2026-12-05. Source: Cloudflare docs, read the same day ([Containers limits](https://developers.cloudflare.com/containers/platform-details/limits/), [Python Workers packages](https://developers.cloudflare.com/workers/languages/python/packages/)). Related: ADR-023.
- **Not in a Worker.** Python Workers run only pure Python packages and packages that have Pyodide or PyEmscripten wheels. Odoo needs lxml, psycopg2 and Pillow, plus a long-running server with cron and a filesystem. The docs page does not list lxml, psycopg2 or Pillow.
- **In a Container, possibly.** Instance types today: lite 1/16 vCPU 256 MiB 2 GB; basic 1/4 vCPU 1 GiB 4 GB; standard-1 1/2 vCPU 4 GiB 8 GB; standard-2 1 vCPU 6 GiB 12 GB; standard-3 2 vCPU 8 GiB 16 GB; standard-4 4 vCPU 12 GiB 20 GB. Image size equals the instance disk. Defaults can be raised on request.
- **Not stated on those pages:** whether the disk is ephemeral, whether outbound raw TCP (needed to reach Postgres) is allowed, GA or beta status, and price. Check before relying on any of them.
- **If tried:** Postgres cannot live in the container. Use an external Postgres, and put the Odoo filestore on R2 with an S3 attachment module (OCA `attachment_s3`).
- **Decision for now:** keep Odoo on the VPS (ADR-023) and put Cloudflare Access (and a Tunnel) in front of it.
