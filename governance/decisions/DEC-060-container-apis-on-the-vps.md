# DEC-060 · Container APIs run on the founder's VPS

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("đối với API cần container, sử dụng VPS của anh")
- Supersedes: none
- Depends on: ADR-002, DEC-053

## Decision
- `evm.compile`, `evm.decompile`, `evm.source.verify` and `evm.storage.diff` run as Docker services on the founder's VPS, bound to 127.0.0.1 behind Caddy, not on Cloudflare Containers (which need the Workers Paid plan).
- The evm Worker calls them over HTTPS at a configured origin and signs every request with the internal HMAC (`INTERNAL_SECRET`); the services reject anything else.
- VPS rules stay: back up to `/opt/backups` first, long jobs with `systemd-run`, never touch omniroute, Caddy changes keep `llm.solo.engineer` answering.
