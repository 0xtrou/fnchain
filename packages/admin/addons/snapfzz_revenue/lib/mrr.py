"""Pure MRR arithmetic. No Odoo imports, so it can be tested with plain unittest.

All money is an integer number of USD cents.
"""

from decimal import ROUND_HALF_UP, Decimal

PLAN_KEYS = ("lite", "pro", "max")
MONTHS_PER_YEAR = 12


def price_to_cents(price):
    """Convert a product list price in dollars (float, int or str) to integer cents."""
    return int((Decimal(str(price)) * 100).quantize(Decimal(1), rounding=ROUND_HALF_UP))


def monthly_cents(plan, billing, prices):
    """Monthly recurring cents for one plan and billing period.

    `prices` maps (plan, "month" | "year") to cents. A yearly price is the full-year
    price, so it is divided by 12 and rounded half up. Unknown combinations give 0.
    """
    if plan not in PLAN_KEYS:
        return 0
    if billing == "year":
        year = prices.get((plan, "year"), 0)
        return (year + MONTHS_PER_YEAR // 2) // MONTHS_PER_YEAR
    if billing == "month":
        return prices.get((plan, "month"), 0)
    return 0


def account_mrr(status, plan, billing, prices):
    """MRR of one account. Canceled accounts and accounts without a plan give 0.

    A past_due account still counts: the customer has not left yet.
    """
    if status == "canceled":
        return 0
    return monthly_cents(plan, billing, prices)


def summarize(accounts, prices):
    """Build the metrics for a list of dicts with id, status, plan and billing.

    Returns a dict with per-account MRR (only accounts with MRR above 0), totals,
    the per-plan split and the past-due count.
    """
    by_account = {}
    by_plan = {key: 0 for key in PLAN_KEYS}
    past_due = 0
    for acc in accounts:
        cents = account_mrr(acc["status"], acc["plan"], acc["billing"], prices)
        if cents <= 0:
            continue
        by_account[acc["id"]] = cents
        by_plan[acc["plan"]] += cents
        if acc["status"] == "past_due":
            past_due += 1
    return {
        "by_account": by_account,
        "by_plan": by_plan,
        "mrr": sum(by_account.values()),
        "subscribers": len(by_account),
        "past_due": past_due,
    }


def diff(previous, current):
    """Compare two {account id: mrr cents} maps, or None when there is no earlier snapshot.

    Without an earlier snapshot there is no baseline, so everything is zero.
    New: paying now, not paying before. Churned: paying before, not paying now.
    Net new MRR is the change in total MRR, so it also contains upgrades and downgrades.
    """
    if previous is None:
        return {"new": 0, "churned": 0, "churned_mrr": 0, "net_new_mrr": 0}
    new_ids = set(current) - set(previous)
    gone_ids = set(previous) - set(current)
    return {
        "new": len(new_ids),
        "churned": len(gone_ids),
        "churned_mrr": sum(previous[i] for i in gone_ids),
        "net_new_mrr": sum(current.values()) - sum(previous.values()),
    }
