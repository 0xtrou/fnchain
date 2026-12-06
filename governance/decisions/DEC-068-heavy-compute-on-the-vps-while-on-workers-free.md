# DEC-068 · While on the Workers Free plan, heavy compute runs on the VPS engine host

- Status: Decided
- Date: 2026-12-06
- Decided by: founder (2026-12-06)
- Supersedes: none
- Depends on: DEC-065, ADR-002, MEM-045

## Decision
- While the Cloudflare account stays on the Workers Free plan (about 10 ms of CPU per invocation, `[limits] cpu_ms` refused), the APIs and jobs that need more CPU run on the founder's VPS, in an engine host container, not in Workers.
- Workers keep the gateway, billing, identity, usage, D1 and R2. A chain Worker forwards a heavy call to the VPS and the jobs Worker forwards the compute step of a heavy job; neither gives the VPS a credential for R2, D1 or billing.
- Which APIs are heavy is measured (MEM-046) and written in the catalog (`"host": "vps"` on a version), not decided by hand in code.
- Design: ADR-045.
