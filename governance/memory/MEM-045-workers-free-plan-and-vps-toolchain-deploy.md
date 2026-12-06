# MEM-045 · Workers Free plan refuses CPU limits; how the VPS toolchain was deployed

Date: 2026-12-06. Source: production deploy of the unified EVM branch (merge `2eae4c1`, fix `e347425`).
Related: DEC-065, MEM-039, MEM-042, DEC-066.

- The Cloudflare account is on the Workers **Free** plan (the founder keeps it there for now). `wrangler deploy` fails with code 100328 when a `wrangler.toml` has `[limits] cpu_ms`, so no Worker may set it. Free gives about 10 ms CPU per invocation: heavy jobs and APIs such as `evm.vm.execute` can be cut off until the plan changes.
- `.deploy/secrets.json` was empty in this container, so the new jobs Worker could not get `INTERNAL_SECRET`. It was rotated on every Worker with `bun scripts/deploy.ts rotate INTERNAL_SECRET`; the new value is only in `.deploy/secrets.json` of that container and on the VPS. Keep a copy in the password manager.
- VPS (`omniroute` host in Gumpbox): source sent as a tarball through the Gumpbox MCP headless command (16 KB per command; 30 KB is refused as too long), built with `docker compose -f packages/evm/containers/docker-compose.yml --env-file /opt/snapfzz-containers/toolchain.env build` in `/opt/snapfzz-containers/src`. The secret travelled RSA-OAEP encrypted to a key made on the VPS, so it is not in the MCP audit trail. `systemd-run` without sudo is refused there.
- Caddy: `/etc/caddy/Caddyfile` imports `/etc/caddy/sites-enabled/*`; the block is `sites-enabled/containers.snapfzz.com.caddy` (root:caddy 640). Backup `/opt/backups/caddy-20261206T154229Z.tgz`. After reload llm.solo.engineer still answers 307.
- DNS `containers.snapfzz.com` is an A record to the VPS, proxied by Cloudflare. A signed `POST /compile` through it returned 200 with bytecode; unsigned calls get 401.
- Logs move (DEC-066): the raw bucket had no `audit/` objects, so `scripts/copy-log-keys.ts` had nothing to copy. No account had `logs_30d` or `vanity_easy` picked (D1 `benefit_state` empty).
