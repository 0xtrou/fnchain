# MEM-035 · Odoo static files are cached for a week; run VPS upgrades with systemd-run

- Date: 2026-12-06 (console logo fix and `snapfzz_access` install on the VPS).
- Odoo serves `/<module>/static/...` with `Cache-Control: public, max-age=604800`. Cloudflare caches it at the edge too, and the deploy token has no Cache Purge permission. A replaced image keeps showing the old file for up to 7 days.
- Guard: when a theme image changes, change its URL (`?v=N` in the SCSS or JS that references it) and bump the addon version. The asset bundle is rebuilt by `-u <addon>`, so the new URL ships with it.
- A long job started through the VPS MCP with `nohup ... &` dies when the MCP command returns. `sudo -n systemd-run --unit=<name> --working-directory=/opt/snapfzz-admin bash -c "..."` survives; write a `finished rc=$?` line to a log and poll it.
- Odoo upgrade pattern: stop odoo, `docker compose -p snapfzz-admin run --rm -T odoo odoo -d snapfzz -u <addons> --stop-after-init --no-http`, then `up -d odoo`.
- Related: DEC-053, ADR-023, MEM-034.
