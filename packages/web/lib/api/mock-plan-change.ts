// Mock of the billing Worker's plan change (ADR-047): an upgrade applies now with the prorated
// difference and extra credits by the same fraction; a downgrade waits for the period end.
import { annual, plans } from "../config";
import { toMc } from "../credits";
import { ApiError } from "./errors";
import type { BillingPeriod, BillingState, PlanChangeQuote, PlanId } from "./types";

type Input = { plan_id: string; billing: BillingPeriod };

/** One period's price in cents: the monthly list price, or the yearly price after the annual discount. */
function periodCents(planId: string, billing: BillingPeriod): number {
  const p = plans.find((x) => x.id === planId);
  if (!p) throw new ApiError(400, { type: "invalid_input", code: "billing.unknown_plan", message: "No such plan.", field: "plan_id" });
  const month = p.price_usd_month * 100;
  return billing === "year" ? month * 12 - Math.round((month * 12 * Math.round(annual.discount * 100)) / 100) : month;
}

export function createPlanChangeMock(state: () => BillingState, now: () => Date) {
  function quote(input: Input): PlanChangeQuote {
    const s = state();
    const sub = s.subscription;
    if (!sub) throw new ApiError(409, { type: "conflict", code: "no_subscription", message: "This action needs an active LITE, PRO or MAX plan." });
    if (sub.plan_id === input.plan_id && sub.billing === input.billing) {
      throw new ApiError(409, { type: "conflict", code: "billing.already_subscribed", message: "The account already has an active subscription to this plan and billing period." });
    }
    const [oldC, newC] = [periodCents(sub.plan_id, sub.billing), periodCents(input.plan_id, input.billing)];
    const up = sub.billing !== input.billing ? input.billing === "year" : newC >= oldC;
    const [start, end, t] = [Date.parse(sub.period_start), Date.parse(sub.period_end), now().getTime()];
    const left = Math.min(Math.max(end - t, 0), end - start) / Math.max(end - start, 1);
    const resets = up && sub.billing !== input.billing;
    const credit = (id: string) => toMc(plans.find((p) => p.id === id)?.credits_month ?? 0);
    const base = { plan_id: input.plan_id as PlanId, billing: input.billing, from: { plan_id: sub.plan_id, billing: sub.billing }, resumes_plan: sub.cancel_at_period_end };
    if (!up) return { ...base, direction: "downgrade", applies_at: sub.period_end, charge_usd_cents: 0, extra_credits: 0, new_period: true, period_end: sub.period_end };
    return {
      ...base,
      direction: "upgrade",
      applies_at: now().toISOString(),
      charge_usd_cents: (resets ? newC : Math.round(newC * left)) - Math.round(oldC * left),
      extra_credits: resets ? 0 : Math.floor((credit(input.plan_id) - credit(sub.plan_id)) * left),
      new_period: resets,
      period_end: resets ? new Date(t + 365 * 86_400_000).toISOString() : sub.period_end,
    };
  }

  function change(input: Input): BillingState {
    const q = quote(input);
    const s = state();
    const sub = s.subscription!;
    sub.cancel_at_period_end = false;
    if (q.direction === "downgrade") {
      s.scheduled_change = { plan_id: q.plan_id, billing: q.billing, from: q.applies_at };
      return s;
    }
    s.scheduled_change = null;
    sub.plan_id = q.plan_id;
    sub.billing = q.billing;
    if (q.new_period) {
      sub.period_start = q.applies_at;
      sub.period_end = q.period_end;
      s.balance.monthly = toMc(plans.find((p) => p.id === q.plan_id)?.credits_month ?? 0);
    } else {
      s.balance.monthly += q.extra_credits;
    }
    s.balance.total = s.balance.monthly + s.balance.bonus + s.balance.prepaid;
    return s;
  }

  function cancelScheduled(): BillingState {
    const s = state();
    if (!s.scheduled_change) throw new ApiError(404, { type: "not_found", code: "billing.no_scheduled_change", message: "There is no downgrade waiting for the next renewal." });
    s.scheduled_change = null;
    return s;
  }

  return { quote, change, cancelScheduled };
}
