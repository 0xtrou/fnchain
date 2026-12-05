import requests

from odoo import fields, models
from odoo.exceptions import UserError


class SaleOrder(models.Model):
    _inherit = "sale.order"

    snapfzz_account_id = fields.Many2one("snapfzz.account", string="Snapfzz account")
    snapfzz_pay_url = fields.Char("Payment link", readonly=True, copy=False)

    def action_snapfzz_payment_link(self):
        """Ask the billing Worker for a payment link for this quotation (ADR-024, console-api.md section 7).
        The Worker creates the Polar checkout and returns a pay_url. Odoo never calls Polar."""
        self.ensure_one()
        params = self.env["ir.config_parameter"].sudo()
        base = (params.get_param("snapfzz.admin_api_base") or "").rstrip("/")
        token = params.get_param("snapfzz.admin_token")
        if not (base and token):
            raise UserError("Set snapfzz.admin_api_base and snapfzz.admin_token in System Parameters first.")
        if not self.snapfzz_account_id:
            raise UserError("Pick the Snapfzz account this quotation is for.")
        line = self.order_line[:1]
        code = (line.product_id.default_code or "").split("-")
        body = {"account_id": self.snapfzz_account_id.external_id}
        if len(code) == 3 and code[0] == "snapfzz" and code[1] in ("lite", "pro", "max"):
            body.update(plan_id=code[1], billing=code[2])
        else:
            body.update(credits=int(sum(self.order_line.mapped("product_uom_qty"))))
        res = requests.post(
            f"{base}/v1/admin/payment-links", json=body, headers={"Authorization": f"Bearer {token}"}, timeout=30
        )
        if not res.ok:
            raise UserError(f"The billing service refused the request ({res.status_code}).")
        self.snapfzz_pay_url = res.json().get("pay_url")
        return True
