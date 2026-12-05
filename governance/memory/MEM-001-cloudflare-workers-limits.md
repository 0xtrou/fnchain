# MEM-001 · Cloudflare Workers and Containers limits

- Date: 2026-12-03, rechecked 2026-12-05.
- **Workers Paid:**
  - 128 MB memory per isolate;
  - CPU up to 5 min per request (default 30 s);
  - 1 s startup;
  - 64 MiB script size, uncompressed, with no compressed limit (page modified 2026-11-25);
  - 10,000 subrequests by default, configurable to 10M.
- **Containers:** up to 4 vCPU / 12 GiB / 20 GB disk per instance. No GPU.
- **Browser Run** (formerly Browser Rendering) has screenshot and PDF quick actions.
- Source: developers.cloudflare.com/workers/platform/limits.
- Related: ADR-002, MEM-005.
