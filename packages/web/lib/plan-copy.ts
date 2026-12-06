import { annual, catalog, planById, tierById, type PlanConfig } from "./config";
import { formatNumber, planPerks, shortMillions, type Billing } from "./pricing";
import { toMc } from "./credits";
import { guaranteeLabels } from "./labels";

export const planTaglines: Record<string, string> = {
  lite: "For side projects and bots",
  pro: "For apps in production",
  max: "For teams at scale",
};

export const planColors: Record<string, string> = { lite: "#E5E5E5", pro: "#ff9900", max: "#FACC15" };

export function apiCount(): number {
  return catalog.length;
}

export function chainCount(): number {
  return new Set(catalog.map((a) => a.chain).filter((c) => c !== "multi")).size;
}

/** Calls a plan covers at the cheapest tier. */
export function decodeCalls(plan: PlanConfig): string {
  const perCall = toMc(tierById("instant")?.credits ?? "0.001");
  return shortMillions(Math.floor(toMc(plan.credits_month) / Math.max(1, perCall)));
}

export function apisLine(plan: PlanConfig): string {
  if (!plan.tiers_allowed.includes("heavy")) return "Instant, light and document APIs";
  return plan.priority_queue ? "All APIs, priority job queue" : "All APIs, including jobs and GPU";
}

export function slaLine(plan: PlanConfig): string | null {
  return plan.sla ? `${plan.sla}% uptime SLA` : null;
}

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${formatNumber(n)} ${n === 1 ? one : many}`;
}

export function perkLine(plan: PlanConfig, billing: Billing): { perks: string; draws: string } {
  const p = planPerks(plan, billing, annual);
  const g = plan.gacha_monthly_guarantee ? `, ${guaranteeLabels[plan.gacha_monthly_guarantee] ?? plan.gacha_monthly_guarantee}` : "";
  return { perks: `${plural(p.slots, "perk")} you pick`, draws: `${plural(p.draws, "draw")}${g}` };
}

export function planBy(id: string): PlanConfig {
  return planById(id);
}
