from odoo import api, fields, models
from odoo.exceptions import UserError

from ..lib import cloudflare, policy
from ..models.secret import client, manifest, notify


class SetSecretWizard(models.TransientModel):
    """Set one secret on every Worker that uses it (ADR-035).

    A generated value exists only in memory while it is sent. An entered value is cleared from this
    form as soon as it is sent; Odoo also deletes old forms of this kind on its own.
    """

    _name = "snapfzz.secret.set.wizard"
    _description = "Set a secret"
    _transient_max_hours = 0.25

    secret_name = fields.Selection(selection="_secret_names", required=True, string="Secret")
    source = fields.Selection([("generate", "Generate a random value"), ("enter", "Enter a value")], required=True, default="enter")
    value = fields.Char()
    can_generate = fields.Boolean(compute="_compute_info")
    kind = fields.Selection([("platform", "Platform"), ("provider", "Provider")], compute="_compute_info")
    workers = fields.Text(compute="_compute_info", string="Set on")
    effect = fields.Text(compute="_compute_info", string="What changes")

    @api.model
    def _secret_names(self):
        return [(n, n) for n in policy.names(manifest())]

    @api.depends("secret_name")
    def _compute_info(self):
        m = manifest()
        for w in self:
            n = w.secret_name or ""
            w.can_generate = n in policy.GENERATED
            w.kind = policy.kind(n) if n else False
            w.workers = "\n".join(policy.targets(m, n)) if n else ""
            w.effect = policy.LOCKED.get(n) or policy.EFFECT.get(n, "") if n else ""

    @api.onchange("secret_name")
    def _onchange_secret_name(self):
        self.source = "generate" if self.secret_name in policy.GENERATED else "enter"

    def action_apply(self):
        self.ensure_one()
        name = self.secret_name
        generated = self.source == "generate"
        value = policy.generate() if generated else policy.clean(self.value)
        self.value = False
        m = manifest()
        cf = client(self.env)
        Log = self.env["snapfzz.secret.log"]
        try:
            deployed = set(cf.scripts())
            already = [w for w in policy.targets(m, name) if w in deployed and name in cf.secret_names(w)]
            workers, param = policy.plan(m, name, value, generated, already)
        except (policy.PolicyError, cloudflare.CloudflareError) as exc:
            raise UserError(str(exc)) from None

        done, failed = [], []
        for w in workers:
            if w not in deployed:
                failed.append(f"{w}: not deployed yet")
                continue
            try:
                cf.put_secret(w, name, value)
                done.append(w)
            except cloudflare.CloudflareError as exc:
                failed.append(f"{w}: {exc}")
        if param and done:
            self.env["ir.config_parameter"].sudo().set_param(param, value)
        del value

        outcome = "done" if not failed else ("partial" if done else "failed")
        Log.record(name, "generate" if generated else "set", done, outcome, "\n".join(failed))
        Binding = self.env["snapfzz.secret.binding"].sudo()
        now = fields.Datetime.now()
        for b in Binding.search([("name", "=", name), ("worker_id.name", "in", done)]):
            b.write({"present": True, "changed_at": now, "changed_by": self.env.user.id})

        if outcome == "done":
            extra = f" Odoo's {param} was updated too." if param else ""
            return notify(f"{name} set", f"Set on {len(done)} Workers.{extra}")
        if outcome == "partial":
            return notify(f"{name} partly set", f"Set on {len(done)} of {len(workers)} Workers. Set it again to bring every Worker to the same value.\n" + "\n".join(failed), "warning")
        return notify(f"{name} not set", "\n".join(failed), "danger")
