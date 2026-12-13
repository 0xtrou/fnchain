"""Pure arithmetic tests. They run with plain `python3 -m unittest` and inside Odoo."""

import importlib.util
import pathlib
import unittest

_path = pathlib.Path(__file__).resolve().parent.parent / "lib" / "mrr.py"
_spec = importlib.util.spec_from_file_location("fnchain_mrr_lib", _path)
mrr = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(mrr)

PRICES = {
    ("lite", "month"): 2900,
    ("lite", "year"): 27840,
    ("pro", "month"): 14900,
    ("pro", "year"): 143040,
    ("max", "month"): 59900,
    ("max", "year"): 575040,
}


class MrrLibTest(unittest.TestCase):
    def test_price_to_cents(self):
        self.assertEqual(mrr.price_to_cents(278.4), 27840)
        self.assertEqual(mrr.price_to_cents(29), 2900)
        self.assertEqual(mrr.price_to_cents("1430.4"), 143040)

    def test_monthly_and_yearly(self):
        self.assertEqual(mrr.monthly_cents("pro", "month", PRICES), 14900)
        self.assertEqual(mrr.monthly_cents("pro", "year", PRICES), 11920)
        self.assertEqual(mrr.monthly_cents("lite", "year", PRICES), 2320)

    def test_yearly_rounds_half_up(self):
        self.assertEqual(mrr.monthly_cents("lite", "year", {("lite", "year"): 1206}), 101)
        self.assertEqual(mrr.monthly_cents("lite", "year", {("lite", "year"): 1205}), 100)

    def test_zero_cases(self):
        self.assertEqual(mrr.account_mrr("canceled", "pro", "month", PRICES), 0)
        self.assertEqual(mrr.account_mrr("active", "none", "month", PRICES), 0)
        self.assertEqual(mrr.account_mrr("active", "pro", False, PRICES), 0)
        self.assertEqual(mrr.account_mrr("past_due", "pro", "month", PRICES), 14900)

    def test_summarize(self):
        accounts = [
            {"id": 1, "status": "active", "plan": "lite", "billing": "month"},
            {"id": 2, "status": "active", "plan": "pro", "billing": "year"},
            {"id": 3, "status": "past_due", "plan": "max", "billing": "month"},
            {"id": 4, "status": "canceled", "plan": "max", "billing": "month"},
            {"id": 5, "status": "active", "plan": "none", "billing": False},
        ]
        out = mrr.summarize(accounts, PRICES)
        self.assertEqual(out["mrr"], 2900 + 11920 + 59900)
        self.assertEqual(out["by_plan"], {"lite": 2900, "pro": 11920, "max": 59900})
        self.assertEqual(out["subscribers"], 3)
        self.assertEqual(out["past_due"], 1)
        self.assertEqual(sorted(out["by_account"]), [1, 2, 3])

    def test_diff(self):
        prev = {1: 2900, 2: 14900, 3: 59900}
        cur = {1: 2900, 2: 11920, 4: 2900}
        out = mrr.diff(prev, cur)
        self.assertEqual(out["new"], 1)
        self.assertEqual(out["churned"], 1)
        self.assertEqual(out["churned_mrr"], 59900)
        self.assertEqual(out["net_new_mrr"], sum(cur.values()) - sum(prev.values()))

    def test_diff_without_baseline(self):
        self.assertEqual(mrr.diff(None, {1: 2900}), {"new": 0, "churned": 0, "churned_mrr": 0, "net_new_mrr": 0})


if __name__ == "__main__":
    unittest.main()
