// Pricing math. Pure functions over the config, all money in integer USD cents.
import type { AnnualConfig, PlanConfig, PromotionConfig } from "./config";

export type Billing = "month" | "year";

export type PlanPrice = {
  billing: Billing;
  /** List price for the period, in cents. A year is 12 months at the monthly list price. */
  list_cents: number;
  /** What is paid for the first period, in cents. */
  total_cents: number;
  discount_cents: number;
  /** Effective price per month during the discounted period, in cents. */
  per_month_cents: number;
  /** Percent off applied, 0 when none. */
  percent_off: number;
  promotion_id: string | null;
  /** Months the discount lasts (12 for yearly). */
  discount_months: number;
};

/** The promotion that is live at `now`, if any. `ends_at` is exclusive. */
export function activePromotion(promos: PromotionConfig[], now: Date, planId?: string): PromotionConfig | null {
  const t = now.getTime();
  return (
    promos.find(
      (p) =>
        Date.parse(p.starts_at) <= t && t < Date.parse(p.ends_at) && (!planId || p.plans.includes(planId)),
    ) ?? null
  );
}

export function offerFor(promo: PromotionConfig | null, billing: Billing) {
  if (!promo) return null;
  const key = billing === "year" ? "yearly" : "monthly";
  return promo.offers.find((o) => o.billing === key) ?? null;
}

/** Last whole day the promotion is live, as a UTC date (ends_at is exclusive). */
export function lastDay(promo: PromotionConfig): Date {
  return new Date(Date.parse(promo.ends_at) - 1);
}

export function planPrice(
  plan: PlanConfig,
  billing: Billing,
  annual: AnnualConfig,
  promo: PromotionConfig | null,
): PlanPrice {
  const monthly = plan.price_usd_month * 100;
  const offer = offerFor(promo, billing);
  if (billing === "year") {
    const list = monthly * 12;
    // A yearly promotion replaces the standard annual discount.
    const pct = offer ? offer.percent_off : Math.round(annual.discount * 100);
    const total = Math.round((list * (100 - pct)) / 100);
    return {
      billing,
      list_cents: list,
      total_cents: total,
      discount_cents: list - total,
      per_month_cents: Math.round(total / 12),
      percent_off: pct,
      promotion_id: offer && promo ? promo.id : null,
      discount_months: 12,
    };
  }
  const pct = offer ? offer.percent_off : 0;
  const total = Math.round((monthly * (100 - pct)) / 100);
  return {
    billing,
    list_cents: monthly,
    total_cents: total,
    discount_cents: monthly - total,
    per_month_cents: total,
    percent_off: pct,
    promotion_id: offer && promo ? promo.id : null,
    discount_months: offer ? offer.duration_months : 0,
  };
}

/** Perks and draws per month. Yearly adds slots and multiplies draws. */
export function planPerks(plan: PlanConfig, billing: Billing, annual: AnnualConfig) {
  const yearly = billing === "year";
  return {
    slots: plan.benefit_slots + (yearly ? annual.extra_benefit_slots : 0),
    draws: plan.gacha_pulls_month * (yearly ? annual.gacha_pulls_multiplier : 1),
  };
}

export function formatUsd(cents: number, opts: { whole?: boolean } = {}): string {
  const dollars = cents / 100;
  const whole = opts.whole && cents % 100 === 0;
  return dollars.toLocaleString("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: whole ? 0 : 2,
    maximumFractionDigits: whole ? 0 : 2,
  });
}

export function formatNumber(n: number): string {
  return n.toLocaleString("en-US");
}

/** "3M", "20M", "100M" for round credit counts. */
export function shortMillions(n: number): string {
  return n % 1_000_000 === 0 ? `${n / 1_000_000}M` : formatNumber(n);
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "5 Jan" or "5 Jan 2027", always in UTC so server and browser agree. */
export function formatDay(d: Date, withYear = false): string {
  const base = `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]}`;
  return withYear ? `${base} ${d.getUTCFullYear()}` : base;
}

export function formatIsoDay(iso: string, withYear = true): string {
  return formatDay(new Date(iso), withYear);
}

export function formatTimeUtc(iso: string): string {
  const d = new Date(iso);
  return `${String(d.getUTCHours()).padStart(2, "0")}:${String(d.getUTCMinutes()).padStart(2, "0")} UTC`;
}
