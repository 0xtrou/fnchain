import type { Metadata } from "next";
import { privateMetadata } from "@/lib/seo/metadata";
import { notFound } from "next/navigation";
import { Logo } from "@/components/Logo";
import { getMock } from "@/lib/api/mock";
import { isMock } from "@/lib/env";
import { formatCredits } from "@/lib/credits";
import { formatUsd } from "@/lib/pricing";
import { safeNext } from "@/lib/safe-next";
import { payMockOrder } from "./actions";
import { BILLING_ENABLED } from "@/lib/site";

export const metadata: Metadata = privateMetadata("Mock checkout");

export default async function MockCheckout({ params, searchParams }: { params: Promise<{ order: string }>; searchParams: Promise<{ return?: string }> }) {
  // Billing is off by default on a self-hosted deployment (ADR-054).
  if (!BILLING_ENABLED) notFound();
  if (!isMock()) notFound();
  const { order: id } = await params;
  const { return: ret } = await searchParams;
  const order = getMock().order(id);
  if (!order) notFound();
  const action = payMockOrder.bind(null, id, safeNext(ret, "/app/billing"));
  return (
    <div className="center-page">
      <div className="center-top"><Logo /><span className="pill">Mock payment provider</span></div>
      <div className="card center-card wide">
        <h1 style={{ fontSize: 24, lineHeight: "32px", fontWeight: 600 }}>Pay {formatUsd(order.total_usd_cents)}</h1>
        <p className="muted">
          {order.kind === "topup" ? `Top-up of ${formatCredits(order.credits ?? 0)} credits` : `${(order.plan_id ?? "").toUpperCase()} plan, billed ${order.billing === "year" ? "yearly" : "monthly"}`}
        </p>
        <p className="notice">Order {order.id} is {order.status}. No money moves in mock mode.</p>
        <form action={action}>
          <button type="submit" className="btn dark block" style={{ height: 48 }} disabled={order.status === "paid"}>
            {order.status === "paid" ? "Already paid" : "Pay"}
          </button>
        </form>
      </div>
    </div>
  );
}
