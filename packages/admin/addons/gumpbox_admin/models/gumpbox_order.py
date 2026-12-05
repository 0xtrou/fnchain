from odoo import api, fields, models


class GumpboxOrder(models.Model):
    _name = "gumpbox.order"
    _inherit = ["gumpbox.sales.mixin"]
    _description = "Gumpbox platform order"
    _order = "ordered_at desc, id desc"

    external_id = fields.Char("Order id", required=True, index=True, copy=False)
    account_id = fields.Many2one("gumpbox.account", required=True, ondelete="cascade", index=True)
    kind = fields.Selection([("subscription", "Subscription"), ("topup", "Top-up")], required=True)
    plan = fields.Char()
    billing = fields.Char()
    credits = fields.Integer()
    amount_cents = fields.Integer(required=True)
    amount = fields.Float(compute="_compute_amount", string="Amount (USD)")
    status = fields.Selection(
        [("pending", "Pending"), ("paid", "Paid"), ("failed", "Failed")], default="pending", required=True
    )
    ordered_at = fields.Datetime()

    @api.depends("amount_cents")
    def _compute_amount(self):
        for rec in self:
            rec.amount = rec.amount_cents / 100.0

    @api.model
    def upsert_from_payload(self, data, account):
        vals = {
            "external_id": data["id"],
            "account_id": account.id,
            "kind": data.get("kind") or "subscription",
            "plan": data.get("plan_id"),
            "billing": data.get("billing"),
            "credits": data.get("credits") or 0,
            "amount_cents": data.get("total_usd_cents") or 0,
            "status": data.get("status") or "pending",
            "ordered_at": (data.get("created_at") or "").replace("T", " ").replace("Z", "").split(".")[0] or False,
        }
        rec = self.search([("external_id", "=", vals["external_id"])], limit=1)
        if rec:
            rec.write(vals)
        else:
            rec = self.create(vals)
        if rec.status == "paid":
            rec._book_sale()
        return rec

    def _book_sale(self):
        """Create the sales order and invoice for a paid order, once."""
        self.ensure_one()
        if self.kind == "topup":
            xmlid, label = "gumpbox_admin.product_topup", f"Credit top-up, {self.credits:,} credits"
        else:
            xmlid = f"gumpbox_admin.product_{self.plan}_{self.billing}"
            label = f"{(self.plan or '').upper()} plan, {self.billing}ly"
            if not self.env.ref(xmlid, raise_if_not_found=False):
                self.sale_error = f"No product for {self.plan}/{self.billing}"
                return
        self._create_sale_documents(self.account_id.partner_id, xmlid, self.amount_cents, label)
