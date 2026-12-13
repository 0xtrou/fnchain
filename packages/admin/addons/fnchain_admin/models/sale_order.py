import requests

from odoo import fields, models
from odoo.exceptions import UserError


class SaleOrder(models.Model):
    _inherit = "sale.order"

    fnchain_account_id = fields.Many2one("fnchain.account", string="Fnchain account")
    fnchain_pay_url = fields.Char("Payment link", readonly=True, copy=False)

    def action_fnchain_payment_link(self):
        """Ask the billing Worker for a payment link for this quotation (ADR-024, console-api.md section 7).
        The Worker creates the Polar checkout and returns a pay_url. Odoo never calls Polar."""
        self.ensure_one()
        params = self.env["ir.config_parameter"].sudo()
        base = (params.get_param("fnchain.admin_api_base") or "").rstrip("/")
        token = params.get_param("fnchain.admin_token")
        if not (base and token):
            raise UserError("Set fnchain.admin_api_base and fnchain.admin_token in System Parameters first.")
        if not self.fnchain_account_id:
            raise UserError("Pick the Fnchain account this quotation is for.")
        line = self.order_line[:1]
        code = (line.product_id.default_code or "").split("-")
        body = {"account_id": self.fnchain_account_id.external_id}
        if len(code) == 3 and code[0] == "fnchain" and code[1] in ("lite", "pro", "max"):
            body.update(plan_id=code[1], billing=code[2])
        else:
            body.update(credits=int(sum(self.order_line.mapped("product_uom_qty"))))
        res = requests.post(
            f"{base}/v1/admin/payment-links", json=body, headers={"Authorization": f"Bearer {token}"}, timeout=30
        )
        if not res.ok:
            raise UserError(f"The billing service refused the request ({res.status_code}).")
        self.fnchain_pay_url = res.json().get("pay_url")
        return True
