from odoo import api, fields, models


class GumpboxSettlement(models.Model):
    _inherit = "gumpbox.x402.settlement"

    amount_usd = fields.Float("Amount (USD)", compute="_compute_amount_usd", store=True)

    @api.depends("amount_cents")
    def _compute_amount_usd(self):
        for rec in self:
            rec.amount_usd = rec.amount_cents / 100.0
