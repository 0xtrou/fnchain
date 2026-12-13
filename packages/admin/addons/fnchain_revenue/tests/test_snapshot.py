from datetime import date

from odoo.tests import TransactionCase, tagged


@tagged("post_install", "-at_install")
class TestRevenueSnapshot(TransactionCase):
    """The tests compare against a baseline snapshot, so accounts already in the database do not matter."""

    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.Snapshot = cls.env["fnchain.revenue.snapshot"]
        cls.Account = cls.env["fnchain.account"]
        cls.prices = cls.Snapshot._plan_prices()
        cls._seq = 0

    def _account(self, plan, billing, status="active"):
        type(self)._seq += 1
        return self.Account.create(
            {
                "external_id": f"rev-test-{self._seq}",
                "email": f"rev-test-{self._seq}@mail.localhost",
                "plan": plan,
                "billing": billing,
                "status": status,
                "signup_date": "2029-01-01 00:00:00",
            }
        )

    def test_prices_come_from_products(self):
        for plan in ("lite", "pro", "max"):
            for billing in ("month", "year"):
                self.assertIn((plan, billing), self.prices)
                self.assertGreater(self.prices[(plan, billing)], 0)

    def test_mrr_monthly_and_yearly(self):
        day1, day2 = date(2030, 1, 1), date(2030, 1, 2)
        base = self.Snapshot._compute_for_day(day1)
        self._account("pro", "month")
        self._account("lite", "year")
        self._account("max", "month", status="canceled")
        self._account("none", False)
        snap = self.Snapshot._compute_for_day(day2)
        pro = self.prices[("pro", "month")]
        lite_year = (self.prices[("lite", "year")] + 6) // 12
        self.assertEqual(snap.mrr_cents - base.mrr_cents, pro + lite_year)
        self.assertEqual(snap.arr_cents, snap.mrr_cents * 12)
        self.assertEqual(snap.mrr_pro_cents - base.mrr_pro_cents, pro)
        self.assertEqual(snap.mrr_lite_cents - base.mrr_lite_cents, lite_year)
        self.assertEqual(snap.mrr_max_cents, base.mrr_max_cents)
        self.assertEqual(snap.active_subscribers - base.active_subscribers, 2)
        self.assertEqual(snap.new_subscribers, 2)
        self.assertEqual(snap.net_new_mrr_cents, pro + lite_year)
        self.assertAlmostEqual(snap.mrr, snap.mrr_cents / 100.0)

    def test_past_due_counts_but_is_reported(self):
        base = self.Snapshot._compute_for_day(date(2030, 2, 1))
        self._account("lite", "month", status="past_due")
        snap = self.Snapshot._compute_for_day(date(2030, 2, 2))
        self.assertEqual(snap.mrr_cents - base.mrr_cents, self.prices[("lite", "month")])
        self.assertEqual(snap.past_due_subscribers - base.past_due_subscribers, 1)

    def test_churn_detection(self):
        keep = self._account("lite", "month")
        leave = self._account("max", "month")
        before = self.Snapshot._compute_for_day(date(2030, 3, 1))
        self.assertIn(leave, before.account_ids)
        leave.status = "canceled"
        after = self.Snapshot._compute_for_day(date(2030, 3, 2))
        self.assertEqual(after.churned_subscribers, 1)
        self.assertEqual(after.churned_mrr_cents, self.prices[("max", "month")])
        self.assertEqual(after.new_subscribers, 0)
        self.assertEqual(after.net_new_mrr_cents, -self.prices[("max", "month")])
        self.assertIn(keep, after.account_ids)
        self.assertNotIn(leave, after.account_ids)

    def test_idempotent_upsert(self):
        day = date(2030, 4, 1)
        self._account("pro", "month")
        first = self.Snapshot._compute_for_day(day)
        second = self.Snapshot._compute_for_day(day)
        self.assertEqual(first, second)
        self.assertEqual(self.Snapshot.search_count([("date", "=", day)]), 1)
        self.assertEqual(first.mrr_cents, second.mrr_cents)

    def test_topup_and_x402_for_the_day(self):
        day = date(2031, 6, 15)
        account = self._account("none", False)
        order = self.env["fnchain.order"]
        order.create(
            {
                "external_id": "rev-topup-1",
                "account_id": account.id,
                "kind": "topup",
                "amount_cents": 1000,
                "status": "paid",
                "ordered_at": "2031-06-15 10:00:00",
            }
        )
        order.create(
            {
                "external_id": "rev-topup-2",
                "account_id": account.id,
                "kind": "topup",
                "amount_cents": 5000,
                "status": "pending",
                "ordered_at": "2031-06-15 11:00:00",
            }
        )
        order.create(
            {
                "external_id": "rev-topup-3",
                "account_id": account.id,
                "kind": "topup",
                "amount_cents": 700,
                "status": "paid",
                "ordered_at": "2031-06-16 00:00:00",
            }
        )
        settlement = self.env["fnchain.x402.settlement"]
        for idx, (calls, cents) in enumerate([(100, 250), (40, 100)]):
            settlement.create(
                {
                    "external_id": f"rev-x402-{idx}",
                    "payer": f"0xpayer{idx}",
                    "chain": "base",
                    "asset": "USDC",
                    "calls": calls,
                    "amount_cents": cents,
                    "day": day,
                }
            )
        snap = self.Snapshot._compute_for_day(day)
        self.assertEqual(snap.topup_cents, 1000)
        self.assertEqual(snap.x402_cents, 350)
        self.assertEqual(snap.x402_calls, 140)

    def test_backfill_creates_one_row_per_day(self):
        records = self.Snapshot.action_backfill(3)
        self.assertEqual(len(records), 3)
        again = self.Snapshot.action_backfill(3)
        self.assertEqual(records, again)

    def test_account_computed_fields(self):
        acc = self._account("pro", "year")
        acc.signup_date = "2020-01-01 00:00:00"
        self.assertEqual(acc.mrr_cents, (self.prices[("pro", "year")] + 6) // 12)
        self.assertAlmostEqual(acc.mrr, acc.mrr_cents / 100.0)
        self.assertGreaterEqual(acc.months_active, 12)
        acc.status = "canceled"
        self.assertEqual(acc.mrr_cents, 0)
