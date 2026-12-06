//! JSON shapes of the console API (`console-api.md` §4) built from config and
//! account state, so the Worker only serialises them. Account state counts
//! millicredits; every credit amount leaves here as a credit string (ADR-029).

use crate::account::Account;
use crate::entitlements::{ActiveBenefit, FreeCounter, Perks, perks};
use crate::quote::{Billing, QuoteContext, quote_plan};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::time::rfc3339;

/// `GET /v1/pricing`: the three plans with prices at `now` (annual discount
/// and any live promotion applied), tiers, benefits, odds and rewards.
pub fn pricing_view(p: &Pricing, now: i64) -> Value {
    let plans: Vec<Value> = p
        .plans
        .iter()
        .map(|pl| {
            let price = |b: Billing| {
                quote_plan(p, &pl.id, b, now, &QuoteContext::default())
                    .map(|q| q.total_usd_cents)
                    .unwrap_or(pl.price_usd_month * 100 * b.months())
            };
            let year = price(Billing::Year);
            json!({
                "id": pl.id, "name": pl.name, "highlight": pl.highlight,
                "credits_month": pl.credits_month, "rate_limit_rps": pl.rate_limit_rps,
                "benefit_slots": pl.benefit_slots, "gacha_pulls_month": pl.gacha_pulls_month,
                "gacha_monthly_guarantee": pl.gacha_monthly_guarantee,
                "tiers_allowed": pl.tiers_allowed, "priority_queue": pl.priority_queue, "sla": pl.sla,
                "price": {
                    "month_usd_cents": price(Billing::Month),
                    "year_usd_cents": year,
                    "year_per_month_usd_cents": (year + 6) / 12,
                },
            })
        })
        .collect();
    let promotions: Vec<Value> = p
        .promotions
        .iter()
        .map(|pr| {
            let offers: Vec<Value> = pr
                .offers
                .iter()
                .map(|o| {
                    json!({
                        "billing": if o.billing == "yearly" { "year" } else { "month" },
                        "percent_off": o.percent_off, "duration_months": o.duration_months,
                    })
                })
                .collect();
            json!({ "id": pr.id, "name": pr.name, "starts_at": pr.starts_at, "ends_at": pr.ends_at, "offers": offers })
        })
        .collect();
    json!({
        "plans": plans,
        "annual": {
            "discount_pct": p.annual.discount_pct(),
            "extra_benefit_slots": p.annual.extra_benefit_slots,
            "gacha_pulls_multiplier": p.annual.gacha_pulls_multiplier,
        },
        "tiers": p.tiers.iter().map(|t| json!({ "id": t.id, "credits": t.credits, "quoted": t.quoted })).collect::<Vec<_>>(),
        "benefits": p.benefits.iter().map(|b| json!({
            "id": b.id, "name": b.name, "description": b.description, "min_plan": b.min_plan,
            "available": b.effect.implemented(),
        })).collect::<Vec<_>>(),
        "draws": {
            "rarities": p.gacha.rarities.iter().map(|r| json!({ "id": r.id, "name": r.name, "weight": r.weight, "color": r.color })).collect::<Vec<_>>(),
            "rewards": p.gacha.rewards.iter().map(|r| json!({ "id": r.id, "rarity": r.rarity, "name": r.name })).collect::<Vec<_>>(),
            "legendary_hard_pity": p.gacha.pity.legendary_hard_pity,
        },
        "promotions": promotions,
        "topup": {
            "min_credits": p.topup.min_credits, "max_credits": p.topup.max_credits,
            "step_credits": p.topup.step_credits, "suggested_credits": p.topup.suggested_credits,
            "usd_cents_per_thousand_credits": p.topup.usd_cents_per_thousand_credits,
        },
    })
}

/// `GET /state` of the AccountDO.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateView {
    pub test: bool,
    pub plan_id: Option<String>,
    pub billing: Option<String>,
    pub period_start: Option<i64>,
    pub period_end: Option<i64>,
    pub monthly: i64,
    pub bonus: i64,
    pub prepaid: i64,
    pub total: i64,
    pub rps: i64,
    pub tiers_allowed: Vec<String>,
    pub benefits: Vec<ActiveBenefit>,
    pub free_calls: Vec<FreeCounter>,
    pub reservations: i64,
    /// Perks of the live benefits (logs, x402 price, SLA, engineer). Absent
    /// from an AccountDO that was deployed before they existed.
    #[serde(default)]
    pub perks: Option<Perks>,
}

pub fn state_view(a: &Account, now: i64, reservations: i64) -> StateView {
    let bonus = a.wallet.bonus(now);
    StateView {
        test: a.test,
        plan_id: a.settings.plan_id.clone(),
        billing: a.settings.billing.clone(),
        period_start: a.settings.period_start,
        period_end: a.settings.period_end.or(a.test_period_end),
        monthly: a.wallet.monthly,
        bonus,
        prepaid: a.wallet.prepaid,
        total: a.wallet.monthly + bonus + a.wallet.prepaid,
        rps: a.settings.rps,
        tiers_allowed: a.settings.tiers_allowed.clone(),
        benefits: a.settings.benefits.clone(),
        free_calls: a.free.iter().filter(|c| c.remaining > 0).cloned().collect(),
        reservations,
        perks: Some(perks(Pricing::get(), &a.settings, now)),
    }
}

impl StateView {
    /// The console's `perks` object; `None` when the AccountDO predates perks.
    pub fn perks_json(&self) -> Value {
        match &self.perks {
            Some(k) => json!({
                "log_retention_days": k.log_retention_days,
                "logs_export": k.logs_export,
                "x402_plan_price": k.x402_plan_price,
                "sla_percent": k.sla_percent,
                "services": k.services,
            }),
            None => Value::Null,
        }
    }

    /// The console's `Balance`, in credit strings.
    pub fn balance(&self) -> Value {
        json!({
            "monthly": credits_str(self.monthly), "bonus": credits_str(self.bonus),
            "prepaid": credits_str(self.prepaid), "total": credits_str(self.total),
            "period_end": self.period_end.map(rfc3339),
        })
    }

    /// The console's `free_calls` list.
    pub fn free_calls_json(&self) -> Vec<Value> {
        self.free_calls
            .iter()
            .map(|c| json!({ "scope": c.scope, "remaining": c.remaining, "until": c.until.map(rfc3339) }))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snapfzz_shared_core::time::parse_rfc3339;

    #[test]
    fn pricing_view_has_three_plans_with_computed_prices() {
        let p = Pricing::get();
        let v = pricing_view(p, 0);
        assert_eq!(v["plans"].as_array().map(Vec::len), Some(3));
        assert_eq!(v["plans"][1]["price"]["month_usd_cents"], 14_900);
        assert_eq!(v["plans"][1]["price"]["year_usd_cents"], 143_040);
        assert_eq!(v["plans"][1]["price"]["year_per_month_usd_cents"], 11_920);
        assert!(
            v["plans"][0]
                .get("overage_usd_cents_per_thousand_credits")
                .is_none()
        );
        assert_eq!(v["plans"][0]["credits_month"], "3000");
        assert_eq!(v["tiers"][0]["credits"], "0.001");
        assert_eq!(v["tiers"][5]["credits"], Value::Null);
        assert_eq!(v["topup"]["min_credits"], "1000");
        let unavailable: Vec<_> = v["benefits"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["available"] == false)
            .collect();
        assert!(!unavailable.is_empty());
        assert_eq!(v["promotions"][0]["offers"][0]["billing"], "year");
    }

    #[test]
    fn live_promotion_changes_the_prices() {
        let p = Pricing::get();
        let v = pricing_view(p, parse_rfc3339("2026-12-20T00:00:00Z").unwrap());
        assert_eq!(v["plans"][0]["price"]["month_usd_cents"], 1_885);
    }

    #[test]
    fn state_view_totals() {
        let p = Pricing::get();
        let mut a = Account::new_live(p);
        a.wallet.monthly = 10;
        a.wallet.prepaid = 5;
        a.wallet
            .apply(crate::wallet::Bucket::Bonus, 7, Some(100), "t", 0);
        let s = state_view(&a, 0, 2);
        assert_eq!(
            (s.monthly, s.bonus, s.prepaid, s.total, s.reservations),
            (10, 7, 5, 22, 2)
        );
        assert_eq!(state_view(&a, 100, 0).total, 15, "the lot expired");
        assert_eq!(s.balance()["total"], "0.022");
        assert!(s.balance().get("cap_credits").is_none());
    }
}
