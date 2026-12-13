import logging

import requests

from odoo import api, fields, models

_logger = logging.getLogger(__name__)

PLANS = [("none", "No plan"), ("lite", "Lite"), ("pro", "Pro"), ("max", "Max")]
# Pipeline stages in order. A lead only moves forward, except to Cancelled.
STAGE_XMLIDS = {
    "signup": "fnchain_admin.stage_new_signup",
    "key": "fnchain_admin.stage_key_created",
    "call": "fnchain_admin.stage_first_call",
    "paid": "fnchain_admin.stage_paid",
    "cancelled": "fnchain_admin.stage_cancelled",
}
EVENT_STAGE = {
    "account.created": "signup",
    "key.created": "key",
    "usage.first_call": "call",
    "order.paid": "paid",
    "subscription.canceled": "cancelled",
}
# x402 payers have no account, so they never enter the lead pipeline.


class FnchainAccount(models.Model):
    _name = "fnchain.account"
    _description = "Fnchain platform account"
    _order = "signup_date desc, id desc"
    _rec_name = "email"

    external_id = fields.Char("Platform id", required=True, index=True, copy=False)
    email = fields.Char(required=True, index=True)
    name = fields.Char()
    plan = fields.Selection(PLANS, default="none", required=True)
    billing = fields.Selection([("month", "Monthly"), ("year", "Yearly")])
    status = fields.Selection(
        [("active", "Active"), ("past_due", "Past due"), ("canceled", "Canceled")], default="active"
    )
    credits_left = fields.Integer()
    active_keys = fields.Integer()
    signup_date = fields.Datetime()
    last_call_at = fields.Datetime()
    utm_source = fields.Char("UTM source")
    utm_medium = fields.Char("UTM medium")
    utm_campaign = fields.Char("UTM campaign")
    partner_id = fields.Many2one("res.partner", ondelete="set null")
    lead_id = fields.Many2one("crm.lead", ondelete="set null")
    order_ids = fields.One2many("fnchain.order", "account_id")
    revenue_cents = fields.Integer(compute="_compute_revenue", store=True)
    revenue = fields.Float(compute="_compute_revenue", store=True, string="Revenue (USD)")

    @api.depends("order_ids.amount_cents", "order_ids.status")
    def _compute_revenue(self):
        for rec in self:
            paid = rec.order_ids.filtered(lambda o: o.status == "paid")
            rec.revenue_cents = sum(paid.mapped("amount_cents"))
            rec.revenue = rec.revenue_cents / 100.0

    # ---- Event handling ----

    @api.model
    def upsert_from_payload(self, data):
        """Create or update an account from a platform payload. Returns the record."""
        vals = {
            "external_id": data["id"],
            "email": data.get("email") or "",
            "name": data.get("name"),
            "plan": data.get("plan_id") or "none",
            "billing": data.get("billing") or False,
            "status": data.get("status") or "active",
            "credits_left": data.get("credits_left") or 0,
            "active_keys": data.get("keys_active") or 0,
            "signup_date": _to_dt(data.get("created_at")),
            "last_call_at": _to_dt(data.get("last_call_at")),
        }
        utm = data.get("utm") or {}
        vals.update(
            utm_source=utm.get("source"), utm_medium=utm.get("medium"), utm_campaign=utm.get("campaign")
        )
        rec = self.search([("external_id", "=", vals["external_id"])], limit=1)
        if rec:
            rec.write({k: v for k, v in vals.items() if v is not None})
        else:
            rec = self.create(vals)
        rec._ensure_partner_and_lead()
        return rec

    def _ensure_partner_and_lead(self):
        for rec in self:
            if not rec.partner_id and rec.email:
                partner = self.env["res.partner"].search([("email", "=ilike", rec.email)], limit=1)
                rec.partner_id = partner or self.env["res.partner"].create(
                    {"name": rec.name or rec.email, "email": rec.email}
                )
            if not rec.lead_id:
                source = self.env.ref("fnchain_admin.utm_source_signup", raise_if_not_found=False)
                rec.lead_id = self.env["crm.lead"].create(
                    {
                        "name": f"Signup: {rec.email}",
                        "type": "opportunity",
                        # Leads come from the platform. They have no salesperson until someone or an agent takes one.
                        "user_id": False,
                        "partner_id": rec.partner_id.id,
                        "email_from": rec.email,
                        "stage_id": self.env.ref(STAGE_XMLIDS["signup"]).id,
                        "source_id": source.id if source else False,
                        "description": _utm_note(rec),
                    }
                ).id

    def advance(self, step):
        """Move the lead to the stage for `step`. Forward only, except Cancelled."""
        stage = self.env.ref(STAGE_XMLIDS[step])
        for rec in self.filtered("lead_id"):
            lead = rec.lead_id
            if step == "cancelled" or stage.sequence > lead.stage_id.sequence:
                lead.stage_id = stage
            if step == "paid" and not lead.won_status == "won":
                lead.write({"expected_revenue": rec.revenue})
                lead.action_set_won()

    @api.model
    def handle_event(self, event):
        """Apply one webhook event. Duplicate event ids are ignored."""
        data = event.get("data") or {}
        if event["type"] not in ("x402.settled", "order.paid") and "account" not in data and not data.get("account_id"):
            raise KeyError("account")
        seen = self.env["fnchain.event"]
        if seen.search_count([("event_id", "=", event["id"])]):
            return False
        seen.create({"event_id": event["id"], "type": event["type"], "payload": str(event)[:4000]})
        if event["type"] == "x402.settled":
            self.env["fnchain.x402.settlement"].upsert_from_payload(data["settlement"])
            return True
        if event["type"] == "order.paid":
            account = self.upsert_from_payload(data["account"])
            self.env["fnchain.order"].upsert_from_payload(data["order"], account)
        elif "account" in data:
            account = self.upsert_from_payload(data["account"])
        else:
            account = self.search([("external_id", "=", data.get("account_id"))], limit=1)
        step = EVENT_STAGE.get(event["type"])
        if account and step:
            account.advance(step)
        return True

    # ---- Backfill from the Admin API ----

    @api.model
    def _cron_sync(self):
        """Pull accounts and orders changed since the last run. The webhook is the fast path; this repairs gaps."""
        params = self.env["ir.config_parameter"].sudo()
        base = (params.get_param("fnchain.admin_api_base") or "").rstrip("/")
        token = params.get_param("fnchain.admin_token")
        if not base or not token:
            _logger.info("Fnchain sync skipped: admin API base or token is not set")
            return
        since = params.get_param("fnchain.last_sync") or ""
        started = fields.Datetime.now().isoformat() + "Z"
        headers = {"Authorization": f"Bearer {token}"}
        cursor = ""
        while True:
            query = {"updated_since": since, "cursor": cursor, "limit": 200}
            res = requests.get(f"{base}/v1/admin/accounts", params=query, headers=headers, timeout=30)
            res.raise_for_status()
            body = res.json()
            for item in body.get("accounts", []):
                self.upsert_from_payload(item)
            cursor = body.get("next_cursor") or ""
            if not cursor:
                break
        cursor = ""
        while True:
            query = {"updated_since": since, "cursor": cursor, "limit": 200}
            res = requests.get(f"{base}/v1/admin/orders", params=query, headers=headers, timeout=30)
            res.raise_for_status()
            body = res.json()
            for item in body.get("orders", []):
                account = self.search([("external_id", "=", item["account_id"])], limit=1)
                if account:
                    self.env["fnchain.order"].upsert_from_payload(item, account)
                    if item.get("status") == "paid":
                        account.advance("paid")
            cursor = body.get("next_cursor") or ""
            if not cursor:
                break
        params.set_param("fnchain.last_sync", started)


def _to_dt(value):
    """RFC 3339 string to a naive UTC datetime string Odoo accepts."""
    if not value:
        return False
    return value.replace("T", " ").replace("Z", "").split(".")[0]


def _utm_note(rec):
    parts = [p for p in (rec.utm_source, rec.utm_medium, rec.utm_campaign) if p]
    return "Signed up from: " + " / ".join(parts) if parts else "Signed up on the platform."
