from odoo import api, fields, models


class CrmLead(models.Model):
    _inherit = "crm.lead"

    snapfzz_account_id = fields.Many2one(
        "snapfzz.account",
        string="Snapfzz account",
        compute="_compute_snapfzz_account_id",
        search="_search_snapfzz_account_id",
    )
    snapfzz_email = fields.Char(related="snapfzz_account_id.email", string="Account email")
    snapfzz_plan = fields.Selection(related="snapfzz_account_id.plan", string="Plan")
    snapfzz_status = fields.Selection(related="snapfzz_account_id.status", string="Status")
    snapfzz_credits_left = fields.Integer(related="snapfzz_account_id.credits_left", string="Credits left")
    snapfzz_revenue = fields.Float(related="snapfzz_account_id.revenue", string="Revenue (USD)")
    snapfzz_active_keys = fields.Integer(related="snapfzz_account_id.active_keys", string="Active keys")
    snapfzz_last_call_at = fields.Datetime(related="snapfzz_account_id.last_call_at", string="Last API call")
    snapfzz_order_ids = fields.One2many(related="snapfzz_account_id.order_ids", string="Orders")
    days_in_stage = fields.Integer(compute="_compute_days_in_stage", string="Days in stage")

    def _compute_snapfzz_account_id(self):
        accounts = self.env["snapfzz.account"].search([("lead_id", "in", self.ids)])
        by_lead = {account.lead_id.id: account for account in accounts}
        for lead in self:
            lead.snapfzz_account_id = by_lead.get(lead.id, False)

    def _search_snapfzz_account_id(self, operator, value):
        accounts = self.env["snapfzz.account"]
        if value is False and operator in ("=", "!="):
            linked = accounts.search([("lead_id", "!=", False)]).lead_id
            return [("id", "in" if operator == "!=" else "not in", linked.ids)]
        if isinstance(value, str):
            found = accounts.search([("email", operator, value)])
        else:
            found = accounts.search([("id", operator, value)])
        return [("id", "in", found.lead_id.ids)]

    @api.depends("date_last_stage_update")
    def _compute_days_in_stage(self):
        now = fields.Datetime.now()
        for lead in self:
            since = lead.date_last_stage_update
            # Clamped: a stage set in the same second can sit a moment after "now".
            lead.days_in_stage = max(0, (now - since).days) if since else 0

    def action_snapfzz_mark_won(self):
        return self.action_set_won_rainbowman()

    def action_snapfzz_mark_lost(self):
        return self.action_set_lost()
