import logging

from odoo import fields, models

_logger = logging.getLogger(__name__)


class GumpboxSalesMixin(models.AbstractModel):
    """Turns a paid platform record into a confirmed sales order and a posted invoice (ADR-024)."""

    _name = "gumpbox.sales.mixin"
    _description = "Create the sales order and invoice for a paid record"

    sale_order_id = fields.Many2one("sale.order", readonly=True, copy=False)
    invoice_id = fields.Many2one("account.move", readonly=True, copy=False)
    sale_error = fields.Char(readonly=True, copy=False)

    def _create_sale_documents(self, partner, product_xmlid, amount_cents, label):
        """One order and one invoice per record. A failure is stored on the record, not raised,
        so the payment is never lost because of a bookkeeping error."""
        self.ensure_one()
        if self.sale_order_id:
            return
        product = self.env.ref(product_xmlid).product_variant_id
        try:
            with self.env.cr.savepoint():
                order = self.env["sale.order"].create(
                    {
                        "partner_id": partner.id,
                        "order_line": [
                            (
                                0,
                                0,
                                {
                                    "product_id": product.id,
                                    "name": label,
                                    "product_uom_qty": 1,
                                    "price_unit": amount_cents / 100.0,
                                },
                            )
                        ],
                    }
                )
                order.action_confirm()
                invoice = order._create_invoices()
                invoice.action_post()
                self.write({"sale_order_id": order.id, "invoice_id": invoice.id, "sale_error": False})
        except Exception as exc:  # noqa: BLE001 - recorded on the record for the team to see
            _logger.exception("Could not create sales documents for %s", self)
            self.sale_error = str(exc)[:250]
