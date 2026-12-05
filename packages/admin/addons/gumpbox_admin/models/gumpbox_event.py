from odoo import fields, models


class GumpboxEvent(models.Model):
    """One received webhook event. The id makes delivery idempotent."""

    _name = "gumpbox.event"
    _description = "Gumpbox webhook event"
    _order = "id desc"

    event_id = fields.Char(required=True, index=True)
    type = fields.Char(required=True)
    payload = fields.Text()
    received_at = fields.Datetime(default=fields.Datetime.now)
