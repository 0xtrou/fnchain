import { annual, plans, promotions, type PromotionConfig } from "./config";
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

/** The Sale for one promotion. */
export function saleFor(promo: PromotionConfig): Sale {
  const y = offerFor(promo, "year");
  const m = offerFor(promo, "month");
  return {
    promo,
    yearlyPct: y?.percent_off ?? 0,
    monthlyPct: m?.percent_off ?? 0,
    monthlyMonths: m?.duration_months ?? 0,
    endsAt: promo.ends_at,
    endLabel: formatDay(lastDay(promo)),
    endLabelYear: formatDay(lastDay(promo), true),
  };
}

/**
 * The promotion that is live when the page is built, from packages/pricing/promotions.json. Marketing pages are
 * prerendered (MEM-059), so this is the build time; the browser then picks the live one from the clock (use-sale.ts).
 * FNCHAIN_NOW pretends it is another moment.
 */
export function buildSale(): Sale | null {
  const promo = activePromotion(promotions, now());
  return promo ? saleFor(promo) : null;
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

/**
 * Everything a prerendered page needs to show the right price at any moment: the window of each promotion, the
 * prices with no promotion and the prices and Sale for each one. Plain data, so a client component can choose
 * from it with the visitor's clock (use-sale.ts) and no request ever reaches the server for it.
 */
export type SaleVariants = {
  /** The promotion live at build time; the server HTML shows it. */
  initialId: string | null;
  windows: { id: string; starts_at: string; ends_at: string }[];
  none: PlanCard[];
  promos: Record<string, { sale: Sale; prices: PlanCard[] }>;
};

export function saleVariants(): SaleVariants {
  const promos: SaleVariants["promos"] = {};
  for (const promo of promotions) {
    const sale = saleFor(promo);
    promos[promo.id] = { sale, prices: planPrices(sale) };
  }
  return {
    initialId: buildSale()?.promo.id ?? null,
    windows: promotions.map((p) => ({ id: p.id, starts_at: p.starts_at, ends_at: p.ends_at })),
    none: planPrices(null),
    promos,
  };
}
