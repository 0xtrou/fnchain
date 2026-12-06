import { annual, plans, promotions, type PromotionConfig } from "./config";
import { connection } from "next/server";
import { now } from "./env";
import { activePromotion, formatDay, lastDay, offerFor, planPrice } from "./pricing";

export type Sale = {
  promo: PromotionConfig;
  yearlyPct: number;
  monthlyPct: number;
  monthlyMonths: number;
  endsAt: string;
  /** "5 Jan", the last day the sale is live. */
  endLabel: string;
  endLabelYear: string;
};

/** The promotion that is live right now, computed per request from packages/pricing/promotions.json. */
export async function currentSale(): Promise<{ now: Date; sale: Sale | null }> {
  await connection();
  const t = now();
  const promo = activePromotion(promotions, t);
  if (!promo) return { now: t, sale: null };
  const y = offerFor(promo, "year");
  const m = offerFor(promo, "month");
  return {
    now: t,
    sale: {
      promo,
      yearlyPct: y?.percent_off ?? 0,
      monthlyPct: m?.percent_off ?? 0,
      monthlyMonths: m?.duration_months ?? 0,
      endsAt: promo.ends_at,
      endLabel: formatDay(lastDay(promo)),
      endLabelYear: formatDay(lastDay(promo), true),
    },
  };
}

export type PlanCard = {
  id: string;
  name: string;
  month: ReturnType<typeof planPrice>;
  year: ReturnType<typeof planPrice>;
};

export function planPrices(sale: Sale | null): PlanCard[] {
  const promo = sale?.promo ?? null;
  return plans.map((p) => ({
    id: p.id,
    name: p.name,
    month: planPrice(p, "month", annual, promo),
    year: planPrice(p, "year", annual, promo),
  }));
}
