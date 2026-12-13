import json
import os
import pathlib

from odoo import api, fields, models
from odoo.exceptions import UserError

from ..lib import cloudflare, policy

MANIFEST = pathlib.Path(__file__).resolve().parent.parent / "data" / "workers.json"
KINDS = [("platform", "Platform"), ("provider", "Provider")]
STATES = [("ok", "Set"), ("missing", "Missing"), ("unexpected", "Not in config")]


def manifest():
    """Workers and their secrets, generated from the deploy config (deploy/example.json)."""
    return policy.load(json.loads(MANIFEST.read_text(encoding="utf-8")))


def client(env):
    """Cloudflare client. Environment variables win over System Parameters, so the token can stay out of the database."""
    params = env["ir.config_parameter"].sudo()
    token = os.environ.get("FNCHAIN_CF_API_TOKEN") or params.get_param("fnchain.cloudflare_api_token")
    account = os.environ.get("FNCHAIN_CF_ACCOUNT_ID") or params.get_param("fnchain.cloudflare_account_id")
    try:
        return cloudflare.Client(token, account)
    except cloudflare.CloudflareError as exc:
        raise UserError(f"{exc} Set fnchain.cloudflare_api_token and fnchain.cloudflare_account_id in System Parameters.") from None


def notify(title, message, kind="success", reload=True):
    action = {"type": "ir.actions.client", "tag": "display_notification", "params": {"title": title, "message": message, "type": kind, "sticky": kind != "success"}}
    if reload:
        action["params"]["next"] = {"type": "ir.actions.client", "tag": "soft_reload"}
    return action


class SecretWorker(models.Model):
    _name = "fnchain.secret.worker"
    _description = "Worker and its secrets"
    _order = "name"

    name = fields.Char(required=True, readonly=True)
    deployed = fields.Boolean(readonly=True, help="The Worker exists in the Cloudflare account.")
    binding_ids = fields.One2many("fnchain.secret.binding", "worker_id", string="Secrets", readonly=True)
    set_count = fields.Integer(compute="_compute_counts", store=True, string="Set")
    missing_count = fields.Integer(compute="_compute_counts", store=True, string="Missing")
    unexpected_count = fields.Integer(compute="_compute_counts", store=True, string="Not in config")
    synced_at = fields.Datetime(readonly=True, string="Checked")

    _name_unique = models.Constraint("UNIQUE(name)", "This Worker is already listed.")

    @api.depends("binding_ids.state")
    def _compute_counts(self):
        for w in self:
            states = w.binding_ids.mapped("state")
            w.set_count = states.count("ok")
            w.missing_count = states.count("missing")
            w.unexpected_count = states.count("unexpected")

    def action_sync(self):
        """Read which secrets each Worker has from Cloudflare. Names only: Cloudflare never returns values."""
        cf = client(self.env)
        m = manifest()
        try:
            deployed = set(cf.scripts())
            found = {name: (set(cf.secret_names(name)) if name in deployed else set()) for name in m}
        except cloudflare.CloudflareError as exc:
            raise UserError(str(exc)) from None
        now = fields.Datetime.now()
        Worker = self.sudo().with_context(active_test=False)
        for name in sorted(m):
            w = Worker.search([("name", "=", name)], limit=1) or Worker.create({"name": name})
            w.write({"deployed": name in deployed, "synced_at": now})
            w._store_bindings(found[name], policy.expected(m, name))
        Worker.search([("name", "not in", list(m))]).unlink()
        missing = sum(len(policy.expected(m, n) - found[n]) for n in m)
        msg = f"{len(m)} Workers checked. " + (f"{missing} secrets missing." if missing else "Every Worker has its secrets.")
        return notify("Secrets checked", msg, "success" if not missing else "warning")

    def _store_bindings(self, have, expected):
        self.ensure_one()
        Binding = self.env["fnchain.secret.binding"].sudo()
        current = {b.name: b for b in self.binding_ids}
        for n in sorted(have | expected):
            vals = {"present": n in have, "expected": n in expected}
            if n in current:
                current[n].write(vals)
            else:
                Binding.create({"worker_id": self.id, "name": n, **vals})
        (self.binding_ids.filtered(lambda b: b.name not in have | expected)).unlink()


class SecretBinding(models.Model):
    _name = "fnchain.secret.binding"
    _description = "Secret on a Worker"
    _order = "worker_id, name"

    worker_id = fields.Many2one("fnchain.secret.worker", required=True, ondelete="cascade", readonly=True, index=True)
    name = fields.Char(required=True, readonly=True, string="Secret")
    kind = fields.Selection(KINDS, compute="_compute_kind", store=True, help="Platform secrets are random values Odoo can generate. Provider secrets come from Google, Apple, X, Polar or Resend.")
    present = fields.Boolean(readonly=True, string="On Cloudflare")
    expected = fields.Boolean(readonly=True, string="In config")
    state = fields.Selection(STATES, compute="_compute_state", store=True)
    effect = fields.Char(compute="_compute_effect", string="When changed")
    changed_at = fields.Datetime(readonly=True, string="Changed in Odoo")
    changed_by = fields.Many2one("res.users", readonly=True)

    _worker_name_unique = models.Constraint("UNIQUE(worker_id, name)", "This secret is already listed for the Worker.")

    @api.depends("name")
    def _compute_kind(self):
        for b in self:
            b.kind = policy.kind(b.name or "")

    @api.depends("name")
    def _compute_effect(self):
        for b in self:
            b.effect = policy.LOCKED.get(b.name) or policy.EFFECT.get(b.name, "")

    @api.depends("present", "expected")
    def _compute_state(self):
        for b in self:
            b.state = "unexpected" if not b.expected else ("ok" if b.present else "missing")

    def action_set(self):
        self.ensure_one()
        return {
            "type": "ir.actions.act_window",
            "name": f"Set {self.name}",
            "res_model": "fnchain.secret.set.wizard",
            "view_mode": "form",
            "target": "new",
            "context": {"default_secret_name": self.name},
        }

    def action_remove(self):
        """Remove a secret that the deploy config (deploy/example.json) no longer lists."""
        cf = client(self.env)
        for b in self:
            if b.expected:
                raise UserError(f"{b.name} is in the deploy config (deploy/example.json), so {b.worker_id.name} needs it. Only secrets not in the config can be removed.")
            try:
                cf.delete_secret(b.worker_id.name, b.name)
            except cloudflare.CloudflareError as exc:
                self.env["fnchain.secret.log"].record(b.name, "remove", [b.worker_id.name], "failed", str(exc))
                raise UserError(str(exc)) from None
            self.env["fnchain.secret.log"].record(b.name, "remove", [b.worker_id.name], "done", "")
        names = ", ".join(self.mapped("name"))
        self.sudo().unlink()
        return notify("Secret removed", f"Removed {names}.")


class SecretLog(models.Model):
    _name = "fnchain.secret.log"
    _description = "Secret change"
    _order = "id desc"

    name = fields.Char(required=True, readonly=True, string="Secret")
    action = fields.Selection([("generate", "Generated"), ("set", "Entered"), ("remove", "Removed")], required=True, readonly=True)
    workers = fields.Text(readonly=True)
    outcome = fields.Selection([("done", "Done"), ("partial", "Partly done"), ("failed", "Failed")], required=True, readonly=True)
    message = fields.Text(readonly=True)
    user_id = fields.Many2one("res.users", required=True, readonly=True, default=lambda self: self.env.user)

    @api.model
    def record(self, name, action, workers, outcome, message):
        """One line per change. Never holds a value."""
        return self.sudo().create({"name": name, "action": action, "workers": "\n".join(workers), "outcome": outcome, "message": message, "user_id": self.env.user.id})
