from odoo import fields, models


class SnapfzzEvent(models.Model):
    """One received webhook event. The id makes delivery idempotent."""

    _name = "snapfzz.event"
    _description = "Snapfzz webhook event"
    _order = "id desc"

    event_id = fields.Char(required=True, index=True)
    type = fields.Char(required=True)
    payload = fields.Text()
    received_at = fields.Datetime(default=fields.Datetime.now)
