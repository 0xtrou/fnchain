import Link from "next/link";
import type { Sale } from "@/lib/sale";

export function SaleBanner({ sale }: { sale: Sale | null }) {
  if (!sale) return null;
  return (
    <Link href="/pricing" className="sale-banner">
      <b>{sale.promo.name}</b> {sale.yearlyPct}% off yearly plans, {sale.monthlyPct}% off monthly. Ends {sale.endLabel}.{" "}
      <span className="u">See pricing</span>
    </Link>
  );
}
