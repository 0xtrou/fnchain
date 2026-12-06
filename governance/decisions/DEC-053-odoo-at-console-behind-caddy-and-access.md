# DEC-053 · Odoo at console.snapfzz.com, through Caddy and Cloudflare Access, for the founder only

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("odoo, em setup caddy và setup domain nhé. cho anh về console.snapfzz.com, cái này chỉ cho anh xài thôi nhé, setup cloudflare access đi"; email "hello@snapfzz.com em nhé, và email otp được rồi, không cần tạo tài khoản cloudflare nhé")
- Supersedes: DEC-031 (the Tunnel part only; Odoo still stays on the VPS)
- Depends on: DEC-031, DEC-024

## Decision
- Odoo runs on the VPS "omniroute" in `/opt/snapfzz-admin` (Odoo 19, Postgres 16, `packages/admin/docker-compose.yml`), bound to `127.0.0.1:8069`.
- The VPS's existing Caddy serves it at `console.snapfzz.com` (`packages/admin/caddy/console.snapfzz.com.caddy`). The DNS record is proxied by Cloudflare. No Tunnel.
- Cloudflare Access protects the hostname. Only `hello@snapfzz.com` may sign in, with a one-time PIN sent by email. No Cloudflare account is needed to sign in.
- Caddy answers 403 unless the request comes from a Cloudflare address, carries the Access JWT, and carries a secret `X-Snapfzz-Origin` header that a zone Transform Rule adds. Cloudflare overwrites that header, so a client cannot forge it, and a request that skips Access never reaches Odoo.

## Consequences
- Ports 80 and 443 were already open for the VPS's other sites. The console host is closed to anything that does not pass Access.
- The platform webhook and the agents need an Access service token and a second Access policy before they can reach `/snapfzz/webhook` and `/jsonrpc`.
- The Cloudflare token used by agents needs Access (apps, policies, organization) and Transform Rules permissions to change this setup.
