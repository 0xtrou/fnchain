from dateutil.relativedelta import relativedelta

from odoo import api, fields, models

from ..lib import mrr as mrr_lib


class SnapfzzAccount(models.Model):
    _inherit = "snapfzz.account"

    mrr_cents = fields.Integer("MRR (cents)", compute="_compute_mrr")
    mrr = fields.Float("MRR (USD)", compute="_compute_mrr")
    lifetime_value = fields.Float("Lifetime value (USD)", related="revenue")
    months_active = fields.Integer(compute="_compute_months_active")

    @api.depends("plan", "billing", "status")
    def _compute_mrr(self):
        prices = self.env["snapfzz.revenue.snapshot"]._plan_prices()
        for rec in self:
            rec.mrr_cents = mrr_lib.account_mrr(rec.status, rec.plan, rec.billing, prices)
            rec.mrr = rec.mrr_cents / 100.0

    @api.depends("signup_date")
    def _compute_months_active(self):
        today = fields.Date.context_today(self)
        for rec in self:
            if not rec.signup_date:
                rec.months_active = 0
                continue
            delta = relativedelta(today, rec.signup_date.date())
            rec.months_active = max(delta.years * 12 + delta.months, 0)
