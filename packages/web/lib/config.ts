// Product data from the config packages. Prices, credits and odds are never hard-coded here (ADR-010).
import apis from "@snapfzz-api/catalog/apis.json";
import benefitsJson from "@snapfzz-api/pricing/benefits.json";
import tiersJson from "@snapfzz-api/pricing/credit-tiers.json";
import gachaJson from "@snapfzz-api/pricing/gacha.json";
import jackpotJson from "@snapfzz-api/pricing/jackpot.json";
import plansJson from "@snapfzz-api/pricing/plans.json";
import promotionsJson from "@snapfzz-api/pricing/promotions.json";

export type PlanId = "lite" | "pro" | "max";

export type PlanConfig = {
  id: PlanId;
  name: string;
  highlight?: string;
  price_usd_month: number;
  /** Whole credits a month (one credit is USD 0.01, ADR-029). */
  credits_month: number;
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
  /** Credits per call as a credit string ("0.005"); null when quoted. */
  credits: string | null;
  quoted?: boolean;
  /** Free local tool tier (CLI): no credits. */
  free?: boolean;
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
export const PICKABLE_EFFECTS = [
  "free_apis", "credits_multiplier", "rate_multiplier", "rollover", "priority_queue",
  "monthly_free_calls", "logs_export", "x402_plan_price", "sla", "service", "monthly_credits_bonus", "white_label",
];
export const isPickable = (b: BenefitConfig) => PICKABLE_EFFECTS.includes(b.effect.type);

export type RarityConfig = { id: string; name: string; weight: number; color: string };
export type RewardConfig = { id: string; rarity: string; name: string; effect: Record<string, unknown> };

export type ApiEntry = {
  id: string;
  endpoint: string;
  name: string;
  chain: string;
  io: string;
  group: string;
  runtime: string;
  credit_tier: string;
  /** Credits per call as a credit string ("0.001"); null when quoted. */
  credits_per_call: string | null;
  /** Set for tools that run in the CLI, free (DEC-062). */
  local?: { command: string; input: string; output: string; example: string };
};

export type ApiGroup = { id: string; name: string; summary: string; why: string };

export const plans = plansJson.plans as PlanConfig[];
export const annual = plansJson.annual as AnnualConfig;
export const promotions = promotionsJson.promotions as PromotionConfig[];
export const tiers = tiersJson.tiers as TierConfig[];
/** USD cents one credit is worth at list price (1). */
export const creditReferenceUsdCents: number = tiersJson.credit_reference_usd_cents;
export const benefits = benefitsJson.benefits as BenefitConfig[];
export const rarities = gachaJson.rarities as RarityConfig[];
export const rewards = gachaJson.rewards as RewardConfig[];
export const legendaryHardPity = gachaJson.pity.legendary_hard_pity;
export const catalog = apis.apis as ApiEntry[];
export const testMode = plansJson.test_mode as { credits_month: number; rate_limit_rps: number; tiers_allowed: string[] };
/** Prepaid top-ups, in whole credits; the price is USD cents per 1,000 credits. */
export const topup = plansJson.topup as {
  min_credits: number;
  max_credits: number;
  step_credits: number;
  suggested_credits: number;
  usd_cents_per_thousand_credits: number;
};
export const catalogGroups = apis.groups as ApiGroup[];

/** The free jackpot (DEC-070). Credits are whole credits; the service reads the same file. */
export type JackpotConfig = {
  id: string;
  name: string;
  starts_at: string;
  ends_at: string | null;
  pots: { id: string; name: string; channel: "web" | "cli"; credits: number }[];
  prizes: { credits: number; weight: number; rarity: string }[];
  daily_spins: number;
  cooldown_minutes: number;
  credit_expiry_hours: number;
  ip_daily_spins: number;
  recent_wins: number;
};
export const jackpot = jackpotJson as JackpotConfig;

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
