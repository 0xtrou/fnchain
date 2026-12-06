//! Pricing config (`packages/pricing/*.json`) compiled into the binary
//! (ADR-010: prices, credits and odds come only from config).

use crate::credits::Credits;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const TIERS_JSON: &str = include_str!("../../../pricing/credit-tiers.json");
const PLANS_JSON: &str = include_str!("../../../pricing/plans.json");
const BENEFITS_JSON: &str = include_str!("../../../pricing/benefits.json");
const GACHA_JSON: &str = include_str!("../../../pricing/gacha.json");
const PROMOTIONS_JSON: &str = include_str!("../../../pricing/promotions.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tier {
    pub id: String,
    pub label: String,
    /// Credits per call (`"0.001"` in config); `None` for quoted tiers.
    pub credits: Option<Credits>,
    #[serde(default)]
    pub quoted: bool,
    /// Free local tools (CLI): no credits at all.
    #[serde(default)]
    pub free: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub price_usd_month: i64,
    pub credits_month: Credits,
    pub benefit_slots: i64,
    pub gacha_pulls_month: i64,
    pub gacha_monthly_guarantee: Option<String>,
    pub rate_limit_rps: i64,
    pub tiers_allowed: Vec<String>,
    pub priority_queue: bool,
    pub sla: Option<f64>,
    #[serde(default)]
    pub highlight: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Annual {
    /// Fraction off (0.2 = 20%). Converted to whole percent with [`Annual::discount_pct`].
    pub discount: f64,
    pub extra_benefit_slots: i64,
    pub gacha_pulls_multiplier: i64,
}

impl Annual {
    pub fn discount_pct(&self) -> i64 {
        (self.discount * 100.0).round() as i64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestMode {
    pub credits_month: Credits,
    pub rate_limit_rps: i64,
    pub tiers_allowed: Vec<String>,
}

/// Prepaid credit top-ups (`plans.json` `topup`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topup {
    pub min_credits: Credits,
    pub max_credits: Credits,
    /// Credits are bought in whole steps, so every amount is exact in cents.
    pub step_credits: Credits,
    pub suggested_credits: Credits,
    /// The credit price: USD cents per 1,000 credits (= per 1,000,000 mc).
    pub usd_cents_per_thousand_credits: i64,
}

/// How long the Logs page reaches back without a benefit (`plans.json` `logs`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logs {
    pub base_retention_days: i64,
}

/// x402 pay-per-call pricing (`plans.json` `x402`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct X402 {
    /// Price of a call over x402 as a multiple of the plan credit price.
    pub markup_multiplier: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BenefitEffect {
    FreeApis {
        apis: Vec<String>,
    },
    CreditsMultiplier {
        percent: i64,
        apis: Vec<String>,
    },
    RateMultiplier {
        value: i64,
    },
    MonthlyFreeCalls {
        api: String,
        calls: i64,
        /// A free call is only used for a job up to this many rows (Merkle distribution).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_rows: Option<i64>,
    },
    MonthlyQuota {
        api: String,
        unit: String,
        amount: i64,
    },
    Rollover {
        months: i64,
    },
    /// Each monthly grant has `percent` more credits.
    MonthlyCreditsBonus {
        percent: i64,
    },
    X402PlanPrice,
    RetentionDays {
        days: i64,
    },
    PriorityQueue,
    WhiteLabel,
    Service,
    Sla {
        percent: f64,
    },
}

impl BenefitEffect {
    /// Whether the server applies this effect today. Benefits whose effect is
    /// not implemented are shown but cannot be picked. Monthly free calls are on
    /// once the API they name ships (it has a released version in the catalog):
    /// billing grants one free-call counter per period (DEC-051).
    pub fn implemented(&self) -> bool {
        match self {
            BenefitEffect::FreeApis { .. }
            | BenefitEffect::CreditsMultiplier { .. }
            | BenefitEffect::RateMultiplier { .. }
            | BenefitEffect::Rollover { .. }
            | BenefitEffect::PriorityQueue
            | BenefitEffect::MonthlyCreditsBonus { .. }
            // retention, x402 price, SLA and the engineer: read from the account settings
            | BenefitEffect::RetentionDays { .. }
            | BenefitEffect::X402PlanPrice
            | BenefitEffect::Sla { .. }
            | BenefitEffect::Service => true,
            BenefitEffect::MonthlyFreeCalls { api, .. } => crate::catalog::Catalog::get()
                .api(api)
                .is_some_and(|a| !a.versions.is_empty()),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Benefit {
    pub id: String,
    pub name: String,
    pub description: String,
    pub list_value_usd_month: i64,
    pub min_plan: String,
    pub effect: BenefitEffect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rarity {
    pub id: String,
    pub name: String,
    pub weight: i64,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RewardEffect {
    /// `value` is a fraction of the plan's monthly credits (0.15 = 15%).
    CreditsPct {
        value: f64,
    },
    CreditsFlat {
        value: Credits,
    },
    BenefitTrial {
        benefit: String,
        days: i64,
    },
    FreeCalls {
        tier: String,
        calls: i64,
    },
    BenefitSlot {
        value: i64,
    },
    FreeJobs {
        api: String,
        jobs: i64,
    },
    DiscountNextInvoice {
        value: f64,
    },
    Bundle {
        bundle: String,
    },
    PlanUpgrade {
        months: i64,
        fallback_on_top_plan: Box<RewardEffect>,
    },
}

impl RewardEffect {
    /// `CreditsPct` as basis points (1/100 of a percent), so credit math stays in integers.
    pub fn bps(value: f64) -> i64 {
        (value * 10_000.0).round() as i64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reward {
    pub id: String,
    pub rarity: String,
    pub name: String,
    pub effect: RewardEffect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pity {
    pub legendary_hard_pity: i64,
}

/// A reward bundle: several effects granted together.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bundle {
    pub id: String,
    pub name: String,
    pub grants: Vec<RewardEffect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gacha {
    pub pity: Pity,
    pub rarities: Vec<Rarity>,
    pub rewards: Vec<Reward>,
    #[serde(default)]
    pub bundles: Vec<Bundle>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    /// `monthly` or `yearly`.
    pub billing: String,
    pub percent_off: i64,
    pub duration_months: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Promotion {
    pub id: String,
    pub name: String,
    pub starts_at: String,
    pub ends_at: String,
    pub plans: Vec<String>,
    pub new_subscriptions_only: bool,
    pub offers: Vec<Offer>,
}

#[derive(Debug, Deserialize)]
struct TiersFile {
    tiers: Vec<Tier>,
}
#[derive(Debug, Deserialize)]
struct PlansFile {
    annual: Annual,
    plans: Vec<Plan>,
    topup: Topup,
    test_mode: TestMode,
    logs: Logs,
    x402: X402,
}
#[derive(Debug, Deserialize)]
struct BenefitsFile {
    benefits: Vec<Benefit>,
}
#[derive(Debug, Deserialize)]
struct PromotionsFile {
    promotions: Vec<Promotion>,
}

#[derive(Debug, Clone)]
pub struct Pricing {
    pub tiers: Vec<Tier>,
    pub annual: Annual,
    pub plans: Vec<Plan>,
    pub topup: Topup,
    pub test_mode: TestMode,
    pub logs: Logs,
    pub x402: X402,
    pub benefits: Vec<Benefit>,
    pub gacha: Gacha,
    pub promotions: Vec<Promotion>,
    /// Short hash of the five config files. Raw events carry it so a window is
    /// always priced with the config that was live at request time.
    pub version: String,
}

impl Pricing {
    pub fn parse(
        tiers: &str,
        plans: &str,
        benefits: &str,
        gacha: &str,
        promos: &str,
    ) -> Result<Self, serde_json::Error> {
        let t: TiersFile = serde_json::from_str(tiers)?;
        let p: PlansFile = serde_json::from_str(plans)?;
        let b: BenefitsFile = serde_json::from_str(benefits)?;
        let g: Gacha = serde_json::from_str(gacha)?;
        let pr: PromotionsFile = serde_json::from_str(promos)?;
        let mut h = Sha256::new();
        for s in [tiers, plans, benefits, gacha, promos] {
            h.update(s.as_bytes());
        }
        let version = hex::encode(&h.finalize()[..6]);
        Ok(Pricing {
            tiers: t.tiers,
            annual: p.annual,
            plans: p.plans,
            topup: p.topup,
            test_mode: p.test_mode,
            logs: p.logs,
            x402: p.x402,
            benefits: b.benefits,
            gacha: g,
            promotions: pr.promotions,
            version,
        })
    }

    pub fn get() -> &'static Pricing {
        static P: OnceLock<Pricing> = OnceLock::new();
        P.get_or_init(|| {
            Pricing::parse(
                TIERS_JSON,
                PLANS_JSON,
                BENEFITS_JSON,
                GACHA_JSON,
                PROMOTIONS_JSON,
            )
            .unwrap_or_else(|e| panic!("pricing config: {e}"))
        })
    }

    pub fn tier(&self, id: &str) -> Option<&Tier> {
        self.tiers.iter().find(|t| t.id == id)
    }
    /// Millicredits per call for a tier; `None` for quoted tiers.
    pub fn tier_mc(&self, id: &str) -> Option<i64> {
        self.tier(id).and_then(|t| t.credits).map(Credits::mc)
    }
    pub fn plan(&self, id: &str) -> Option<&Plan> {
        self.plans.iter().find(|p| p.id == id)
    }
    pub fn plan_rank(&self, id: &str) -> Option<usize> {
        self.plans.iter().position(|p| p.id == id)
    }
    pub fn benefit(&self, id: &str) -> Option<&Benefit> {
        self.benefits.iter().find(|b| b.id == id)
    }
    pub fn bundle(&self, id: &str) -> Option<&Bundle> {
        self.gacha.bundles.iter().find(|b| b.id == id)
    }
    pub fn reward(&self, id: &str) -> Option<&Reward> {
        self.gacha.rewards.iter().find(|r| r.id == id)
    }
    pub fn rarity_rank(&self, id: &str) -> Option<usize> {
        self.gacha.rarities.iter().position(|r| r.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads() {
        let p = Pricing::get();
        assert_eq!(p.plans.len(), 3);
        assert_eq!(p.tier_mc("instant"), Some(1));
        assert_eq!(p.tier_mc("container"), Some(500));
        assert_eq!(p.tier_mc("local"), None);
        assert!(p.tier("local").unwrap().free);
        assert_eq!(p.plan("lite").unwrap().credits_month.mc(), 3_000_000);
        assert_eq!(p.test_mode.credits_month.mc(), 100_000);
        assert_eq!(p.gacha.rarities.iter().map(|r| r.weight).sum::<i64>(), 100);
        assert_eq!(p.version.len(), 12);
        assert_eq!(p.annual.discount_pct(), 20);
        assert!(p.benefit("wallet_x2").unwrap().effect.implemented());
        assert_eq!(RewardEffect::bps(0.15), 1500);
        assert_eq!(p.topup.usd_cents_per_thousand_credits, 1200);
        assert_eq!(p.topup.min_credits.to_string(), "1000");
        assert!(p.bundle("launch_pack").is_some());
    }
}
