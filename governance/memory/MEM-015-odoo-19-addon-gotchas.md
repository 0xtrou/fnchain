# MEM-015 · Odoo 19 addon gotchas, and how to test an addon without Docker

- Date: 2026-12-05. Source: installing the `packages/admin` addons on a real Odoo 19 database. Related: ADR-023.
- **Test without Docker.** The official nightly source is at `https://nightly.odoo.com/19.0/nightly/src/odoo_19.0.latest.tar.gz` (about 330 MB). It needs Python 3.13 (a venv works), the `requirements.txt` without `python-ldap`, `gevent` and `psycopg2` (use `psycopg2-binary`), and a Postgres 16 server (`initdb` and `pg_ctl` as a non-root user). Run `python -m odoo -d <db> --addons-path=<src>/odoo/addons,packages/admin/addons -i <addons> --test-enable --test-tags /<addon> --stop-after-init`. `compileall` and an XML parse do not catch any of the problems below.
- **Search views:** `<group string="Group by">` is invalid in Odoo 19. Put the group-by `<filter>` elements directly in `<search>`, after a `<separator/>`.
- **Upgrade (`-u`):** `<delete id="module.xmlid">` raises when the xmlid is already gone. Remove stock records in a `post_init_hook` (runs at install only).
- **Model ids:** `crm.tag` has the xmlid `sales_team.model_crm_tag`, not `crm.model_crm_tag`.
- **Mail test:** `mail.template.send_mail` leaves `email_to` empty when the partner is a recipient. Assert on `recipient_ids`, not `email_to`.
- **Navbar colors:** Odoo reads `--NavBar-entry-backgroundColor` and falls back to the primary color. With an ink primary the menu entries turn ink on ink. Set the variable, do not restyle the entries.
- **Leads from the platform have no salesperson.** Odoo's default "My pipeline" filter hides them. Use an action without it. Created records default to `OdooBot` as salesperson unless `user_id` is set to `False`.
- **Odoo 19 syntax confirmed to load:** `<list>` views, `invisible="expr"`, `models.Constraint`, `statusbar` on a Many2one with `clickable`.
