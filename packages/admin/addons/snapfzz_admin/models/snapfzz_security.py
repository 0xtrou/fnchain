import json
import logging
from datetime import datetime, timezone

import requests

from odoo import api, fields, models
from odoo.exceptions import UserError

_logger = logging.getLogger(__name__)

TIMEOUT = 30
KINDS = [
    ("ip", "IP address"),
    ("fp", "Fingerprint"),
    ("email", "Email"),
    ("email_domain", "Email domain"),
    ("account", "Account"),
]
SURFACES = [
    ("api", "api"),
    ("mcp", "mcp"),
    ("auth", "auth"),
    ("billing", "billing"),
    ("usage", "usage"),
    # The status probe is gone (DEC-074); events it recorded before then still carry this surface.
    ("status", "status"),
    ("web", "web"),
]
EVENT_KINDS = [("severe", "Severe signature"), ("burst", "Burst")]


def _ms_to_dt(ms):
    """Unix milliseconds to a naive UTC datetime Odoo stores."""
    if not ms:
        return False
    return datetime.fromtimestamp(ms / 1000, tz=timezone.utc).replace(tzinfo=None)


def _platform(env):
    params = env["ir.config_parameter"].sudo()
    base = (params.get_param("snapfzz.security_api_base") or params.get_param("snapfzz.feedback_api_base") or "").rstrip("/")
    token = params.get_param("snapfzz.admin_token")
    if not base or not token:
        return None, None
    return base, {"Authorization": f"Bearer {token}"}


def _call(env, method, path, **kwargs):
    """One call to the security admin API (ADR-033). Errors become a UserError with the platform's message."""
    base, headers = _platform(env)
    if not base:
        raise UserError("Set snapfzz.security_api_base (or snapfzz.feedback_api_base) and snapfzz.admin_token in System Parameters.")
    try:
        res = requests.request(method, f"{base}{path}", headers=headers, timeout=TIMEOUT, **kwargs)
    except requests.RequestException as exc:
        raise UserError(f"The platform could not be reached: {exc}") from exc
    if res.status_code >= 400:
        try:
            detail = res.json().get("error", {}).get("message") or res.text[:200]
        except ValueError:
            detail = res.text[:200]
        raise UserError(f"The platform answered {res.status_code}: {detail}")
    return res.json()


class SnapfzzSecurityBan(models.Model):
    """A ban, mirrored from the platform (ADR-033). Creating or deleting one here calls the platform first,
    so Odoo never holds a ban the edge does not enforce. Bans are the owner's manual action: the edge guard
    never writes one."""

    _name = "snapfzz.security.ban"
    _description = "Snapfzz security ban"
    _order = "banned_at desc, id desc"
    _rec_name = "value"

    external_id = fields.Char("Platform id", readonly=True, index=True, copy=False)
    kind = fields.Selection(KINDS, required=True, default="ip", index=True)
    value = fields.Char(required=True, index=True, help="IP address, fingerprint (32 hex), email, domain or account id (acc_...).")
    note = fields.Text()
    created_by = fields.Char("Banned by", readonly=True)
    banned_at = fields.Datetime(readonly=True)

    _external_id_unique = models.Constraint("unique(external_id)", "A platform ban is mirrored once.")

    def _vals_from(self, b):
        return {
            "external_id": b["id"],
            "kind": b["kind"],
            "value": b["value"],
            "note": b.get("note") or False,
            "created_by": b.get("created_by"),
            "banned_at": _ms_to_dt(b.get("created_at")),
        }

    @api.model_create_multi
    def create(self, vals_list):
        if self.env.context.get("snapfzz_sync"):
            return super().create(vals_list)
        out = self.browse()
        for vals in vals_list:
            data = _call(
                self.env,
                "POST",
                "/v1/admin/security/bans",
                json={"kind": vals.get("kind") or "ip", "value": vals.get("value") or "", "note": vals.get("note") or None, "created_by": self.env.user.name},
            )
            ban = data["ban"]
            existing = self.search([("external_id", "=", ban["id"])], limit=1)
            if existing:
                out |= existing
            else:
                out |= super().create([self._vals_from(ban)])
        return out

    def write(self, vals):
        if not self.env.context.get("snapfzz_sync") and set(vals) & {"kind", "value"}:
            raise UserError("A ban cannot be changed. Remove it and add a new one.")
        return super().write(vals)

    def unlink(self):
        if not self.env.context.get("snapfzz_sync"):
            for rec in self.filtered("external_id"):
                try:
                    _call(self.env, "DELETE", f"/v1/admin/security/bans/{rec.external_id}", params={"removed_by": self.env.user.name})
                except UserError as exc:
                    if "404" not in str(exc):
                        raise
        return super().unlink()

    @api.model
    def _sync(self):
        """Pull every platform ban; drop local copies of bans removed elsewhere."""
        seen = set()
        cursor = ""
        mirror = self.with_context(snapfzz_sync=True)
        while True:
            body = _call(self.env, "GET", "/v1/admin/security/bans", params={"cursor": cursor, "limit": 200})
            for b in body.get("bans", []):
                seen.add(b["id"])
                rec = mirror.search([("external_id", "=", b["id"])], limit=1)
                if rec:
                    rec.write(self._vals_from(b))
                else:
                    mirror.create([self._vals_from(b)])
            cursor = body.get("next_cursor") or ""
            if not cursor:
                break
        mirror.search([("external_id", "not in", list(seen))]).unlink()


class SnapfzzSecurityEvent(models.Model):
    """A watch event (ADR-033): a severe path signature or a burst the edge guard refused. Read-only mirror,
    synced every 5 minutes, oldest first."""

    _name = "snapfzz.security.event"
    _description = "Snapfzz security watch event"
    _order = "seen_at desc, id desc"
    _rec_name = "signature_label"

    external_id = fields.Char("Platform id", required=True, index=True, readonly=True)
    seen_at = fields.Datetime("Seen at", index=True, readonly=True)
    surface = fields.Selection(SURFACES, index=True, readonly=True)
    kind = fields.Selection(EVENT_KINDS, index=True, readonly=True)
    signature_id = fields.Char("Signature", index=True, readonly=True)
    signature_label = fields.Char("What", readonly=True)
    ip = fields.Char("IP", index=True, readonly=True)
    fp = fields.Char("Fingerprint", index=True, readonly=True)
    browser_like = fields.Boolean(readonly=True)
    ban_candidate = fields.Boolean(readonly=True, help="Not browser-like and not cross-site: a fingerprint ban is safe to consider.")
    cross_site = fields.Boolean(readonly=True, help="Another site made a browser send this request. Never grounds for a ban.")
    status = fields.Integer("Answer", readonly=True)
    method = fields.Char(readonly=True)
    path = fields.Char(readonly=True)
    asn = fields.Integer("ASN", readonly=True)
    as_organization = fields.Char("Network", readonly=True)
    country = fields.Char(readonly=True)
    city = fields.Char(readonly=True)
    colo = fields.Char(readonly=True)
    components = fields.Text("Fingerprint components", readonly=True)
    headers = fields.Text(readonly=True)
    ip_banned = fields.Boolean(compute="_compute_banned")
    fp_banned = fields.Boolean(compute="_compute_banned")

    _external_id_unique = models.Constraint("unique(external_id)", "A platform event is mirrored once.")

    def _compute_banned(self):
        bans = self.env["snapfzz.security.ban"].search([("kind", "in", ["ip", "fp"])])
        ips = set(bans.filtered(lambda b: b.kind == "ip").mapped("value"))
        fps = set(bans.filtered(lambda b: b.kind == "fp").mapped("value"))
        for rec in self:
            rec.ip_banned = rec.ip in ips
            rec.fp_banned = rec.fp in fps

    @api.model
    def _vals_from(self, e):
        net = e.get("network") or {}
        return {
            "external_id": e["id"],
            "seen_at": _ms_to_dt(e.get("created_at")),
            "surface": e.get("surface"),
            "kind": e.get("kind"),
            "signature_id": (e.get("signature") or {}).get("id"),
            "signature_label": (e.get("signature") or {}).get("label"),
            "ip": e.get("ip"),
            "fp": e.get("fp"),
            "browser_like": bool(e.get("browser_like")),
            "ban_candidate": bool(e.get("ban_candidate")),
            "cross_site": bool(e.get("cross_site")),
            "status": e.get("status") or 0,
            "method": e.get("method"),
            "path": e.get("path"),
            "asn": net.get("asn") or 0,
            "as_organization": net.get("as_organization"),
            "country": net.get("country"),
            "city": net.get("city"),
            "colo": net.get("colo"),
            "components": json.dumps(e.get("components") or {}, indent=2, sort_keys=True),
            "headers": json.dumps(e.get("headers") or {}, indent=2, sort_keys=True),
        }

    @api.model
    def _cron_sync(self):
        """Bans first, then events after the stored cursor. A page that fails leaves the cursor where it was."""
        base, _headers = _platform(self.env)
        if not base:
            _logger.info("Snapfzz security sync skipped: API base or token is not set")
            return
        self.env["snapfzz.security.ban"]._sync()
        params = self.env["ir.config_parameter"].sudo()
        cursor = params.get_param("snapfzz.security_events_cursor") or ""
        while True:
            body = _call(self.env, "GET", "/v1/admin/security/events", params={"cursor": cursor, "limit": 200})
            events = body.get("events", [])
            for e in events:
                if not self.search_count([("external_id", "=", e["id"])]):
                    self.create([self._vals_from(e)])
            if events:
                last = events[-1]
                cursor = f"{last['created_at']}.{last['id']}"
                params.set_param("snapfzz.security_events_cursor", cursor)
            if not body.get("next_cursor"):
                break

    def _ban(self, kind, value):
        self.ensure_one()
        note = f"From watch event {self.signature_id} on {self.surface} at {self.seen_at} (path {self.path})."
        self.env["snapfzz.security.ban"].create([{"kind": kind, "value": value, "note": note}])
        return True

    def action_ban_ip(self):
        return self._ban("ip", self.ip)

    def action_ban_fp(self):
        if self.browser_like:
            raise UserError("This client looks like a browser. Ban its IP instead: a browser fingerprint is shared by many people.")
        return self._ban("fp", self.fp)

    def action_open_same_ip(self):
        self.ensure_one()
        return {
            "type": "ir.actions.act_window",
            "name": f"Events from {self.ip}",
            "res_model": "snapfzz.security.event",
            "view_mode": "list,form",
            "domain": [("ip", "=", self.ip)],
        }


class SnapfzzSecuritySettings(models.TransientModel):
    """The owner's switches, read from and saved to the platform."""

    _name = "snapfzz.security.settings"
    _description = "Snapfzz security settings"

    hard_ban = fields.Boolean("Hard ban", help="Off: a severe path probe gets 404. On: 403. Neither writes a ban.")
    auto_watch = fields.Boolean("Record watch events", default=True, help="Off: probes are refused and nothing is recorded.")
    updated_by = fields.Char(readonly=True)

    @api.model
    def default_get(self, fields_list):
        vals = super().default_get(fields_list)
        data = _call(self.env, "GET", "/v1/admin/security/settings")
        vals.update({"hard_ban": data.get("hard_ban", False), "auto_watch": data.get("auto_watch", True), "updated_by": data.get("updated_by")})
        return vals

    def action_save(self):
        self.ensure_one()
        _call(
            self.env,
            "PUT",
            "/v1/admin/security/settings",
            json={"hard_ban": self.hard_ban, "auto_watch": self.auto_watch, "updated_by": self.env.user.name},
        )
        return {"type": "ir.actions.act_window_close"}
