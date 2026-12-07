"use client";

import { formatUsd } from "@/lib/pricing";
import type { SaleVariants } from "@/lib/sale";
import { useSaleState } from "@/lib/use-sale";

/** The "billed yearly" line of a home-page plan card: the one part of the card that depends on the live promotion. */
export function PlanYearNote({ planId, variants }: { planId: string; variants: SaleVariants }) {
  const { sale, prices } = useSaleState(variants);
  const price = prices.find((p) => p.id === planId)!;
  const note = sale ? `${sale.yearlyPct}% off until ${sale.endLabel}` : `${price.year.percent_off}% off`;
  return (
    <span style={{ fontSize: 13 }}>
      <b style={{ fontWeight: 600 }}>{formatUsd(price.year.per_month_cents)} a month</b> <span className="muted">billed yearly, {note}</span>
    </span>
  );
}
