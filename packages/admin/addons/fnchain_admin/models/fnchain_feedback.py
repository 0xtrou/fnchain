import logging

import requests
from markupsafe import Markup, escape

from odoo import api, fields, models
from odoo.exceptions import UserError

from .fnchain_account import _to_dt

_logger = logging.getLogger(__name__)

KINDS = [
    ("bug", "Bug"),
    ("wrong_result", "Wrong result"),
    ("docs", "Docs"),
    ("error_message", "Error message"),
    ("feature", "Feature"),
    ("idea", "Idea"),
    ("other", "Other"),
]
STATUSES = [("open", "Open"), ("answered", "Answered"), ("closed", "Closed")]
AUTHORS = [("agent", "Agent"), ("account", "Account"), ("team", "Fnchain team")]
SENDER = {"agent": "Agent", "account": "Account", "team": "Fnchain team"}
TIMEOUT = 30


class FnchainFeedbackTicket(models.Model):
    """A feedback ticket: the agent's report and the conversation after it (ADR-032). A mirror of
    the platform, keyed by the platform id. Replies and closing go to the platform first, then the
    answer replaces the local copy, so Odoo never holds state the platform does not."""

    _name = "fnchain.feedback.ticket"
    _description = "Fnchain feedback ticket"
    _order = "last_message_at desc, id desc"
    _rec_name = "name"

    external_id = fields.Char("Platform id", required=True, index=True, copy=False)
    name = fields.Char(compute="_compute_name", store=True)
    request_id = fields.Char("Request", index=True)
    account_external_id = fields.Char("Account id", index=True)
    account_id = fields.Many2one("fnchain.account", ondelete="set null", index=True)
    api_id = fields.Char("API", index=True)
    api_version = fields.Integer("API version")
    http_status = fields.Integer("Response status")
    kind = fields.Selection(KINDS, required=True, index=True)
    ticket_status = fields.Selection(STATUSES, string="Status", required=True, default="open", index=True)
    agent = fields.Char()
    reported_at = fields.Datetime()
    last_message_at = fields.Datetime(index=True)
    last_author = fields.Selection(AUTHORS)
    message_ids = fields.One2many("fnchain.feedback.message", "ticket_id")
    conversation = fields.Html(compute="_compute_conversation", sanitize=False)

    @api.depends("api_id", "request_id")
    def _compute_name(self):
        for rec in self:
            rec.name = f"{rec.api_id or 'no API'} · {rec.request_id or rec.external_id}"

    @api.depends("message_ids.body", "message_ids.author", "message_ids.created_at", "message_ids.expected")
    def _compute_conversation(self):
        for rec in self:
            rec.conversation = Markup("").join(m._bubble() for m in rec.message_ids.sorted("created_at"))

    # ---- Platform calls ----

    @api.model
    def _api(self):
        params = self.env["ir.config_parameter"].sudo()
        base = (params.get_param("fnchain.feedback_api_base") or "").rstrip("/")
        token = params.get_param("fnchain.admin_token")
        if not base or not token:
            return None, None
        return base, {"Authorization": f"Bearer {token}"}

    @api.model
    def _call(self, method, path, **kwargs):
        base, headers = self._api()
        if not base:
            raise UserError("Set fnchain.feedback_api_base and fnchain.admin_token in System Parameters.")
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

    # ---- Mirror ----

    @api.model
    def upsert_from_payload(self, data):
        """Create or update a ticket and its messages from `{ticket, messages}`."""
        t = data["ticket"]
        account = self.env["fnchain.account"].search([("external_id", "=", t.get("account_id"))], limit=1)
        vals = {
            "external_id": t["id"],
            "request_id": t.get("request_id"),
            "account_external_id": t.get("account_id"),
            "account_id": account.id or False,
            "api_id": t.get("api_id"),
            "api_version": t.get("api_version") or 0,
            "http_status": t.get("http_status") or 0,
            "kind": t["kind"],
            "ticket_status": t["status"],
            "agent": t.get("agent"),
            "reported_at": _to_dt(t.get("created_at")),
            "last_message_at": _to_dt(t.get("last_message_at")),
            "last_author": t.get("last_author"),
        }
        rec = self.search([("external_id", "=", vals["external_id"])], limit=1)
        if rec:
            rec.write(vals)
        else:
            rec = self.create(vals)
        known = set(rec.message_ids.mapped("external_id"))
        lines = [
            {
                "ticket_id": rec.id,
                "external_id": m["id"],
                "author": m["author"],
                "body": m.get("body") or "",
                "expected": m.get("expected") or False,
                "created_at": _to_dt(m.get("created_at")),
            }
            for m in data.get("messages", [])
            if m["id"] not in known
        ]
        if lines:
            self.env["fnchain.feedback.message"].create(lines)
        return rec

    @api.model
    def _cron_sync(self):
        """Pull tickets changed since the last run, oldest change first. A page that fails leaves the
        marker where it was, so the next run starts again from the same point."""
        base, _headers = self._api()
        if not base:
            _logger.info("Fnchain feedback sync skipped: feedback API base or token is not set")
            return
        params = self.env["ir.config_parameter"].sudo()
        since = params.get_param("fnchain.feedback_last_sync") or ""
        started = fields.Datetime.now().isoformat() + "Z"
        cursor = ""
        while True:
            query = {"updated_since": since, "cursor": cursor, "limit": 100}
            body = self._call("GET", "/v1/admin/feedback/tickets", params=query)
            for item in body.get("tickets", []):
                self.upsert_from_payload(self._call("GET", f"/v1/admin/feedback/tickets/{item['id']}"))
            cursor = body.get("next_cursor") or ""
            if not cursor:
                break
        params.set_param("fnchain.feedback_last_sync", started)

    # ---- Actions ----

    def _refresh(self):
        self.ensure_one()
        self.upsert_from_payload(self._call("GET", f"/v1/admin/feedback/tickets/{self.external_id}"))

    def action_refresh(self):
        for rec in self:
            rec._refresh()
        return True

    def action_close(self):
        for rec in self:
            self.upsert_from_payload(self._call("POST", f"/v1/admin/feedback/tickets/{rec.external_id}/close"))
        return True

    def action_reply(self):
        self.ensure_one()
        return {
            "type": "ir.actions.act_window",
            "name": "Reply",
            "res_model": "fnchain.feedback.reply",
            "view_mode": "form",
            "target": "new",
            "context": {"default_ticket_id": self.id},
        }


class FnchainFeedbackMessage(models.Model):
    _name = "fnchain.feedback.message"
    _description = "Fnchain feedback message"
    _order = "created_at, id"

    ticket_id = fields.Many2one("fnchain.feedback.ticket", required=True, ondelete="cascade", index=True)
    external_id = fields.Char("Platform id", required=True, index=True, copy=False)
    author = fields.Selection(AUTHORS, required=True)
    body = fields.Text()
    expected = fields.Text()
    created_at = fields.Datetime()

    def _bubble(self):
        """One message as HTML. Text is escaped, so a report cannot inject markup into Odoo."""
        self.ensure_one()

        def para(text):
            return Markup("<br/>").join(escape(line) for line in (text or "").splitlines())

        expected = (
            Markup("<p class='mb-0 mt-2'><strong>Expected:</strong> %s</p>") % para(self.expected)
            if self.expected
            else Markup("")
        )
        side = "ms-5 border-primary" if self.author == "team" else "me-5"
        return Markup(
            "<div class='border rounded p-3 mb-2 %s'>"
            "<div class='text-muted small mb-1'><strong>%s</strong> · %s</div>"
            "<div>%s</div>%s</div>"
        ) % (side, SENDER[self.author], self.created_at or "", para(self.body), expected)


class FnchainFeedbackReply(models.TransientModel):
    _name = "fnchain.feedback.reply"
    _description = "Reply to a feedback ticket"

    ticket_id = fields.Many2one("fnchain.feedback.ticket", required=True, ondelete="cascade")
    body = fields.Text("Message", required=True)

    def action_send(self):
        self.ensure_one()
        body = (self.body or "").strip()
        if not body:
            raise UserError("Write a message first.")
        if len(body) > 4000:
            raise UserError("A message is at most 4,000 characters.")
        ticket = self.ticket_id
        data = ticket._call(
            "POST",
            f"/v1/admin/feedback/tickets/{ticket.external_id}/messages",
            json={"body": body, "author": self.env.user.name},
        )
        ticket.upsert_from_payload(data)
        return {"type": "ir.actions.act_window_close"}
