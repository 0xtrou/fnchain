// Numbers for the pricing post, read from packages/pricing and the catalog when the page renders.
// Nothing here is typed in by hand, so a change to credits or plans changes the post.
import apisJson from "@snapfzz-api/catalog/apis.json";
import tiersJson from "@snapfzz-api/pricing/credit-tiers.json";
import plansJson from "@snapfzz-api/pricing/plans.json";
import { isLive } from "../catalog-stats";

type Tier = { id: string; label: string; credits: string | number | null; quoted?: boolean };
type Plan = {
  id: string;
  name: string;
  price_usd_month: number;
  credits_month: number;
  overage_usd_per_thousand_credits?: number;
  overage_usd_per_million_credits?: number;
  tiers_allowed: string[];
};
type Api = { id: string; versions?: { credit_tier: string; status: string; released_at: string; sunset_at: string | null }[] };

const tiers = tiersJson.tiers as Tier[];
const plans = plansJson.plans as Plan[];
const apis = apisJson.apis as unknown as Api[];
const cents = (tiersJson as { credit_reference_usd_cents?: number }).credit_reference_usd_cents ?? 0;

/** Credits as the config writes them ("0.001"), to millicredits. Null for a quoted tier. */
const toMc = (c: string | number | null): number | null => (c === null ? null : Math.round(Number(c) * 1000));

const trim = (n: number, digits: number) => n.toFixed(digits).replace(/\.?0+$/, "");
export const creditText = (mc: number) => trim(mc / 1000, 3);
export const usdText = (n: number) => `$${n >= 1 ? trim(n, 2) : trim(n, 6)}`;
const grouped = (n: number) => n.toLocaleString("en-US");

export type TierFact = { id: string; label: string; credits: string; usd: string; liveApis: number; quoted: boolean };

export function tierFacts(): TierFact[] {
  return tiers.map((t) => {
    const mc = toMc(t.credits);
    const liveApis = apis.filter((a) => isLive(a as never) && a.versions?.some((v) => v.credit_tier === t.id && v.status !== "sunset")).length;
    return {
      id: t.id,
      label: t.label,
      credits: mc === null ? "Quoted" : creditText(mc),
      usd: mc === null ? "Quoted" : usdText((mc / 1000) * (cents / 100)),
      liveApis,
      quoted: mc === null,
    };
  });
}

export type PlanFact = { name: string; price: string; credits: string; instantCalls: string; overage: string; tiers: string };

export function planFacts(): PlanFact[] {
  const instant = toMc(tiers.find((t) => t.id === "instant")?.credits ?? null) ?? 1;
  return plans.map((p) => {
    const perThousand = p.overage_usd_per_thousand_credits ?? (p.overage_usd_per_million_credits ?? 0) / 1000;
    return {
      name: p.name,
      price: `$${p.price_usd_month} a month`,
      credits: grouped(p.credits_month),
      instantCalls: grouped(Math.floor((p.credits_month * 1000) / instant)),
      overage: `$${perThousand} per 1,000 credits`,
      tiers: p.tiers_allowed.join(", "),
    };
  });
}

export const creditUsd = () => usdText(cents / 100);

/** True when every live API sits in a tier that every plan allows. */
export function everyPlanCoversLiveApis(): boolean {
  const live = new Set(tierFacts().filter((t) => t.liveApis > 0).map((t) => t.id));
  return plans.every((p) => [...live].every((t) => p.tiers_allowed.includes(t)));
}
