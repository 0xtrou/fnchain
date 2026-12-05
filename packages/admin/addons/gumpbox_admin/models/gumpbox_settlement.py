from odoo import api, fields, models


class GumpboxSettlement(models.Model):
    """One x402 pay-per-call settlement: a payer wallet, a day, and the calls it paid for.
    The platform aggregates calls per payer and day and sends one event (ADR-015)."""

    _name = "gumpbox.x402.settlement"
    _inherit = ["gumpbox.sales.mixin"]
    _description = "Gumpbox x402 settlement"
    _order = "day desc, id desc"

    external_id = fields.Char("Settlement id", required=True, index=True, copy=False)
    payer = fields.Char("Payer wallet", required=True, index=True)
    chain = fields.Char()
    asset = fields.Char()
    calls = fields.Integer()
    amount_cents = fields.Integer(required=True)
    amount = fields.Float(compute="_compute_amount", string="Amount (USD)")
    day = fields.Date()
    tx_ref = fields.Char("Transaction")
    partner_id = fields.Many2one("res.partner", ondelete="set null")

    @api.depends("amount_cents")
    def _compute_amount(self):
        for rec in self:
            rec.amount = rec.amount_cents / 100.0

    @api.model
    def upsert_from_payload(self, data):
        wallet = data["payer"]
        partner = self.env["res.partner"].search([("ref", "=", wallet)], limit=1) or self.env["res.partner"].create(
            {"name": f"x402 {wallet[:10]}…", "ref": wallet, "comment": "Pays per call with x402. No account."}
        )
        vals = {
            "external_id": data["id"],
            "payer": wallet,
            "chain": data.get("chain"),
            "asset": data.get("asset"),
            "calls": data.get("calls") or 0,
            "amount_cents": data.get("amount_usd_cents") or 0,
            "day": data.get("day"),
            "tx_ref": data.get("tx"),
            "partner_id": partner.id,
        }
        rec = self.search([("external_id", "=", vals["external_id"])], limit=1)
        if rec:
            rec.write(vals)
        else:
            rec = self.create(vals)
        rec._create_sale_documents(partner, "gumpbox_admin.product_x402", rec.amount_cents, f"x402, {rec.calls:,} calls on {rec.day}")
        return rec
