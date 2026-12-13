import type { Metadata } from "next";
import { BenefitsPicker, type BenefitView } from "@/components/BenefitsPicker";
import { withSession } from "@/lib/api";
import { benefits, isPickable, planAtLeast } from "@/lib/config";
import { benefitDescription, benefitName } from "@/lib/labels";
import { formatIsoDay } from "@/lib/pricing";
import { notFound } from "next/navigation";
import { BILLING_ENABLED } from "@/lib/site";

export const metadata: Metadata = { title: "Perks" };

export default async function BenefitsPage() {
  // Billing is off by default on a self-hosted deployment (ADR-054).
  if (!BILLING_ENABLED) notFound();
  const { billing } = await withSession(async (api, t) => ({ billing: await api.billing(t) }), "/app/benefits");
  const plan = billing.subscription?.plan_id ?? "lite";
  const trialUntil = new Map(billing.benefits.trials.map((t) => [t.benefit, formatIsoDay(t.until, false)]));
  const items: BenefitView[] = benefits.map((b) => ({
    id: b.id,
    name: benefitName(b.id),
    description: benefitDescription(b.id),
    minPlan: b.min_plan.toUpperCase(),
    locked: !planAtLeast(plan, b.min_plan),
    soon: !isPickable(b),
    trial: trialUntil.get(b.id) ?? null,
  }));
  return (
    <>
      <div className="page-head">
        <div><h1>Perks</h1><p>Pick the perks that fit your plan. Higher plans unlock more.</p></div>
      </div>
      <BenefitsPicker items={items} slots={billing.benefits.slots} selected={billing.benefits.selected} canChange={billing.benefits.can_change} />
    </>
  );
}
