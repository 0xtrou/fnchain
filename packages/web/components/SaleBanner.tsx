"use client";

import Link from "next/link";
import type { SaleVariants } from "@/lib/sale";
import { useSaleState } from "@/lib/use-sale";

export function SaleBanner({ variants }: { variants: SaleVariants }) {
  const { sale } = useSaleState(variants);
  if (!sale) return null;
  return (
    <Link href="/pricing" className="sale-banner">
      <b>{sale.promo.name}</b> {sale.yearlyPct}% off yearly plans, {sale.monthlyPct}% off monthly. Ends {sale.endLabel}.{" "}
      <span className="u">See pricing</span>
    </Link>
  );
}
