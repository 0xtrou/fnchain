# DEC-031 · Odoo stays on the VPS, behind Cloudflare Access and a Tunnel

- Status: Decided
- Decided: 2026-12-05 by Founder ("Giữ Odoo trên VPS đi em").
- **Decision:** Odoo runs on the VPS the founder already has, not in a Cloudflare Worker or Container. Cloudflare sits in front of it: a Tunnel (no open inbound port) and Cloudflare Access (sign-in for the team, a service token for the platform webhook and for agents). Why: [MEM-016](../memory/MEM-016-odoo-on-cloudflare.md) (Workers cannot run Odoo; Containers would cost about $15 to $35 a month and need an external Postgres).
- Decided by: Founder
- Depends on: DEC-024
- Supersedes: nothing. It settles where [ADR-023](../adrs/ADR-023-admin-on-odoo.md) runs.
