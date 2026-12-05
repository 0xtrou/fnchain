import json
from datetime import datetime, time, timedelta

from odoo import api, fields, models

from ..lib import mrr as mrr_lib

CENTS_FIELDS = (
    "mrr",
    "arr",
    "churned_mrr",
    "net_new_mrr",
    "mrr_lite",
    "mrr_pro",
    "mrr_max",
    "topup",
    "x402",
)


class SnapfzzRevenueSnapshot(models.Model):
    """One row per day with the subscription and pay-per-call revenue metrics.

    Money is stored as integer USD cents. The Float fields are for display, graphs and pivots.
    """

    _name = "snapfzz.revenue.snapshot"
    _description = "Snapfzz revenue snapshot"
    _order = "date desc"
    _rec_name = "date"

    _date_unique = models.Constraint("UNIQUE(date)", "There is already a revenue snapshot for this day.")

    date = fields.Date(required=True, index=True)
    mrr_cents = fields.Integer("MRR (cents)")
    arr_cents = fields.Integer("ARR (cents)")
    active_subscribers = fields.Integer()
    new_subscribers = fields.Integer()
    churned_subscribers = fields.Integer()
    churned_mrr_cents = fields.Integer("Churned MRR (cents)")
    net_new_mrr_cents = fields.Integer("Net new MRR (cents)")
    mrr_lite_cents = fields.Integer("Lite MRR (cents)")
    mrr_pro_cents = fields.Integer("Pro MRR (cents)")
    mrr_max_cents = fields.Integer("Max MRR (cents)")
    topup_cents = fields.Integer("Top-ups (cents)")
    x402_cents = fields.Integer("x402 revenue (cents)")
    x402_calls = fields.Integer("x402 calls")
    past_due_subscribers = fields.Integer()
    account_ids = fields.Many2many(
        "snapfzz.account",
        "snapfzz_revenue_snapshot_account_rel",
        "snapshot_id",
        "account_id",
        string="Paying accounts",
    )
    account_mrr_json = fields.Text("MRR per account", help="JSON map of account id to MRR cents.")

    mrr = fields.Float("MRR (USD)", compute="_compute_usd", store=True)
    arr = fields.Float("ARR (USD)", compute="_compute_usd", store=True)
    churned_mrr = fields.Float("Churned MRR (USD)", compute="_compute_usd", store=True)
    net_new_mrr = fields.Float("Net new MRR (USD)", compute="_compute_usd", store=True)
    mrr_lite = fields.Float("Lite MRR (USD)", compute="_compute_usd", store=True)
    mrr_pro = fields.Float("Pro MRR (USD)", compute="_compute_usd", store=True)
    mrr_max = fields.Float("Max MRR (USD)", compute="_compute_usd", store=True)
    topup = fields.Float("Top-ups (USD)", compute="_compute_usd", store=True)
    x402 = fields.Float("x402 revenue (USD)", compute="_compute_usd", store=True)

    @api.depends(*(f"{name}_cents" for name in CENTS_FIELDS))
    def _compute_usd(self):
        for rec in self:
            for name in CENTS_FIELDS:
                rec[name] = rec[f"{name}_cents"] / 100.0

    # ---- Prices ----

    @api.model
    def _plan_prices(self):
        """{(plan, billing): cents} read from the Odoo products made from the pricing config."""
        prices = {}
        for plan in mrr_lib.PLAN_KEYS:
            for billing in ("month", "year"):
                product = self.env.ref(f"snapfzz_admin.product_{plan}_{billing}", raise_if_not_found=False)
                if product:
                    prices[(plan, billing)] = mrr_lib.price_to_cents(product.list_price)
        return prices

    # ---- Computation ----

    @api.model
    def _compute_for_day(self, day):
        """Compute the snapshot for `day` (a date) and upsert it. Safe to run many times."""
        day = fields.Date.to_date(day)
        day_start = datetime.combine(day, time.min)
        day_end = day_start + timedelta(days=1)

        # Accounts that existed by the end of the day. Today this is every account.
        accounts = self.env["snapfzz.account"].search(
            ["|", ("signup_date", "=", False), ("signup_date", "<", day_end)]
        )
        summary = mrr_lib.summarize(
            [{"id": a.id, "status": a.status, "plan": a.plan, "billing": a.billing} for a in accounts],
            self._plan_prices(),
        )

        previous = self.search([("date", "<", day)], order="date desc", limit=1)
        previous_map = None
        if previous:
            previous_map = {int(k): v for k, v in json.loads(previous.account_mrr_json or "{}").items()}
        change = mrr_lib.diff(previous_map, summary["by_account"])

        topups = self.env["snapfzz.order"].search(
            [
                ("kind", "=", "topup"),
                ("status", "=", "paid"),
                ("ordered_at", ">=", day_start),
                ("ordered_at", "<", day_end),
            ]
        )
        settlements = self.env["snapfzz.x402.settlement"].search([("day", "=", day)])

        by_plan = summary["by_plan"]
        vals = {
            "date": day,
            "mrr_cents": summary["mrr"],
            "arr_cents": summary["mrr"] * 12,
            "active_subscribers": summary["subscribers"],
            "new_subscribers": change["new"],
            "churned_subscribers": change["churned"],
            "churned_mrr_cents": change["churned_mrr"],
            "net_new_mrr_cents": change["net_new_mrr"],
            "mrr_lite_cents": by_plan["lite"],
            "mrr_pro_cents": by_plan["pro"],
            "mrr_max_cents": by_plan["max"],
            "topup_cents": sum(topups.mapped("amount_cents")),
            "x402_cents": sum(settlements.mapped("amount_cents")),
            "x402_calls": sum(settlements.mapped("calls")),
            "past_due_subscribers": summary["past_due"],
            "account_ids": [(6, 0, list(summary["by_account"]))],
            "account_mrr_json": json.dumps({str(k): v for k, v in summary["by_account"].items()}),
        }
        rec = self.search([("date", "=", day)], limit=1)
        if rec:
            rec.write(vals)
        else:
            rec = self.create(vals)
        return rec

    @api.model
    def _cron_compute_today(self):
        return self._compute_for_day(fields.Date.context_today(self))

    @api.model
    def action_backfill(self, days=30):
        """Compute snapshots for the last `days` days, oldest first, so each day diffs against the one before.

        Past days use today's plan, billing and status, limited to accounts that had signed up by then.
        Churn before the first snapshot cannot be known, because the mirror has no cancel date.
        """
        days = max(int(days), 1)
        today = fields.Date.context_today(self)
        records = self.browse()
        for offset in range(days - 1, -1, -1):
            records |= self._compute_for_day(today - timedelta(days=offset))
        return records
