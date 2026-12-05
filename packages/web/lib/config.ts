// Product data from the config packages. Prices, credits and odds are never hard-coded here (ADR-010).
import apis from "@gumpbox-api/catalog/apis.json";
import benefitsJson from "@gumpbox-api/pricing/benefits.json";
import tiersJson from "@gumpbox-api/pricing/credit-tiers.json";
import gachaJson from "@gumpbox-api/pricing/gacha.json";
import plansJson from "@gumpbox-api/pricing/plans.json";
import promotionsJson from "@gumpbox-api/pricing/promotions.json";

export type PlanId = "lite" | "pro" | "max";

export type PlanConfig = {
  id: PlanId;
  name: string;
  highlight?: string;
  price_usd_month: number;
  credits_month: number;
  overage_usd_per_million_credits: number;
  benefit_slots: number;
  gacha_pulls_month: number;
  gacha_monthly_guarantee: string | null;
  rate_limit_rps: number;
  tiers_allowed: string[];
  priority_queue: boolean;
  sla: number | null;
};

export type AnnualConfig = { discount: number; extra_benefit_slots: number; gacha_pulls_multiplier: number };

export type PromotionConfig = {
  id: string;
  name: string;
  starts_at: string;
  ends_at: string;
  plans: string[];
  new_subscriptions_only: boolean;
  offers: { billing: "yearly" | "monthly"; percent_off: number; duration_months: number }[];
};

export type TierConfig = {
  id: string;
  label: string;
  credits: number | null;
  quoted?: boolean;
  runtime: string;
};

export type BenefitConfig = {
  id: string;
  name: string;
  description: string;
  list_value_usd_month: number;
  min_plan: PlanId;
  effect: { type: string; [k: string]: unknown };
};

/** Benefit effect types the server implements. Others are shown as "Coming soon" and cannot be picked. */
export const PICKABLE_EFFECTS = ["free_apis", "credits_multiplier", "rate_multiplier", "monthly_free_calls", "rollover"];
export const isPickable = (b: BenefitConfig) => PICKABLE_EFFECTS.includes(b.effect.type);

export type RarityConfig = { id: string; name: string; weight: number; color: string };
export type RewardConfig = { id: string; rarity: string; name: string; effect: Record<string, unknown> };

export type ApiEntry = {
  id: string;
  endpoint: string;
  name_vi: string;
  chain: string;
  io_vi: string;
  group: string;
  runtime: string;
  credit_tier: string;
  credits_per_call: number | null;
};

export type ApiGroup = { id: string; name_vi: string; why_vi: string };

export const plans = plansJson.plans as PlanConfig[];
export const annual = plansJson.annual as AnnualConfig;
export const promotions = promotionsJson.promotions as PromotionConfig[];
export const tiers = tiersJson.tiers as TierConfig[];
export const creditReferenceUsd = tiersJson.credit_reference_usd;
export const benefits = benefitsJson.benefits as BenefitConfig[];
export const rarities = gachaJson.rarities as RarityConfig[];
export const rewards = gachaJson.rewards as RewardConfig[];
export const legendaryHardPity = gachaJson.pity.legendary_hard_pity;
export const catalog = apis.apis as ApiEntry[];
export const testMode = plansJson.test_mode as { credits_month: number; rate_limit_rps: number; tiers_allowed: string[] };
export const catalogGroups = apis.groups as ApiGroup[];

export function planById(id: string): PlanConfig {
  const p = plans.find((x) => x.id === id);
  if (!p) throw new Error(`Unknown plan ${id}`);
  return p;
}

export function tierById(id: string): TierConfig | undefined {
  return tiers.find((t) => t.id === id);
}

export function apiById(id: string): ApiEntry | undefined {
  return catalog.find((a) => a.id === id);
}

const planRank: Record<PlanId, number> = { lite: 0, pro: 1, max: 2 };
export function planAtLeast(plan: string, min: string): boolean {
  return (planRank[plan as PlanId] ?? -1) >= (planRank[min as PlanId] ?? 99);
}
