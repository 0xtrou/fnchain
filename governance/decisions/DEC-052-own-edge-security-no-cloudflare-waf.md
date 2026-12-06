# DEC-052 · Our own edge security layer, no Cloudflare WAF

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("mình không dùng WAF của Cloudflare mà tự build như seitrace-workspace"; "nghiên cứu bagaofficial security packages, đưa qua đây quản lý luôn")
- Supersedes: none
- Depends on: ADR-002, MEM-028

## Decision
1. **No Cloudflare WAF.** We do not use Cloudflare's managed rules or zone rate-limiting rules. We also stop using the Workers Rate Limiting binding.
2. **We build our own layer.** It ports the guard from th.legal (bagaofficial) and the ban list from seitrace-workspace into a `packages/security` domain, as described in ADR-033.
3. **Odoo manages it.** Bans, watch events and settings are managed from the Odoo admin, the same way as feedback and accounts.

## Consequences
- ADR-033 records the design.
- MEM-029 replaces MEM-028's recommendation on the rate-limiting binding.
- Volume floods that are larger than one isolate can count are still absorbed by Cloudflare's network-level DDoS protection, which is always on and is not the WAF.
