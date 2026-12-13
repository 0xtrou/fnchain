import type { Metadata } from "next";
import Link from "next/link";
import { BillingPanels } from "./panels";
import { OrdersTable } from "@/components/tables/OrdersTable";
import { withSession } from "@/lib/api";
import { annual, plans, planById, topup } from "@/lib/config";
import { formatCredits, toMc } from "@/lib/credits";
import { benefitName } from "@/lib/labels";
import { formatDay, formatIsoDay, formatNumber, formatUsd, planPrice } from "@/lib/pricing";
import { buildSale } from "@/lib/sale";
import { notFound } from "next/navigation";
import { BILLING_ENABLED } from "@/lib/site";

export const metadata: Metadata = { title: "Billing" };

export default async function BillingPage({ searchParams }: { searchParams: Promise<{ order?: string }> }) {
  // Billing is off by default on a self-hosted deployment (ADR-054).
  if (!BILLING_ENABLED) notFound();
  const sp = await searchParams;
  const { billing, orders } = await withSession(async (api, t) => {
    const [billing, orders] = await Promise.all([api.billing(t), api.orders(t)]);
    return { billing, orders };
  }, "/app/billing");
  const sale = buildSale();
  const sub = billing.subscription;
  const plan = sub ? planById(sub.plan_id) : null;
  const price = plan && sub ? planPrice(plan, sub.billing, annual, null) : null;
  // Balances are millicredits; the plan grant is whole credits in config.
  const planMc = plan ? toMc(plan.credits_month) : 0;
  const usedMonthly = plan ? Math.max(0, planMc - billing.balance.monthly) : 0;
  const usedPct = plan ? Math.min(100, Math.round((usedMonthly / planMc) * 100)) : 0;
  const ordered = sp.order ? orders.orders.find((o) => o.id === sp.order) : undefined;
  const bd = billing.balance;
  const periodEnd = sub ? formatIsoDay(sub.period_end) : "";

  const yearlyHint = sale
    ? `Yearly: ${sale.yearlyPct}% off until ${sale.endLabel}, plus 1 perk and ${annual.gacha_pulls_multiplier}× draws.`
    : `Yearly: ${Math.round(annual.discount * 100)}% off, plus ${annual.extra_benefit_slots} perk and ${annual.gacha_pulls_multiplier}× draws.`;

  return (
    <>
      <div className="page-head"><h1>Billing</h1></div>

      {ordered && (
        <div className={ordered.status === "paid" ? "notice ok" : "notice"} role="status">
          {ordered.status === "paid" ? "Payment received. Your account is updated." : "Waiting for the payment to clear. Refresh in a moment."}
        </div>
      )}

      <div className="cols-auto">
        <section className="card panel" style={{ padding: 20 }}>
          <div className="panel-head"><h2>Plan</h2><Link href="/pricing" className="muted" style={{ fontSize: 13 }}>Compare plans</Link></div>
          {plan && sub && price ? (
            <>
              <div>
                <span className="big-fig">{plan.name[0] + plan.name.slice(1).toLowerCase()}</span>
                <span className="muted"> · {formatUsd(sub.billing === "year" ? price.per_month_cents : plan.price_usd_month * 100)} a month{sub.billing === "year" ? ", billed yearly" : ""}</span>
              </div>
              <div className="muted" style={{ fontSize: 14 }}>
                {sub.cancel_at_period_end ? "Ends" : "Renews"} {periodEnd}
                {sub.status === "past_due" && " · Payment failed"}
              </div>
              {billing.scheduled_change && <BillingPanels.Scheduled planId={billing.scheduled_change.plan_id} from={billing.scheduled_change.from} />}
              <div className="stack" style={{ gap: 6 }}>
                <div className="row" style={{ justifyContent: "space-between", fontSize: 13, gap: 8, flexWrap: "wrap" }}>
                  <span className="muted">Monthly credits</span>
                  <span className="num">{formatCredits(usedMonthly)} of {formatNumber(plan.credits_month)} used</span>
                </div>
                <div className="bar-track" role="img" aria-label={`${usedPct}% of monthly credits used`}><div style={{ width: `${usedPct}%` }} /></div>
              </div>
              <div><BillingPanels.Cancel cancelAtEnd={sub.cancel_at_period_end} periodEnd={periodEnd} /></div>
            </>
          ) : (
            <p className="muted">You have no plan. Choose one below.</p>
          )}
        </section>
        <section className="card panel" style={{ padding: 20 }}>
          <h2>When credits run out</h2>
          <p className="muted" style={{ fontSize: 14 }}>Calls use monthly credits first, then top-ups. When both are used up, calls stop and nothing more is charged. Top up or change plan to continue.</p>
        </section>
      </div>

      <section className="card panel" style={{ padding: 20 }}>
        <h2>Credits</h2>
        <div className="credit-figs">
          <div><span className="fl">Monthly</span><span className="cv num">{formatCredits(bd.monthly)}</span></div>
          <div><span className="fl">Bonus</span><span className="cv num">{formatCredits(bd.bonus)}</span></div>
          <div><span className="fl">Prepaid</span><span className="cv num">{formatCredits(bd.prepaid)}</span><span className="fc">no expiry</span></div>
          <div><span className="fl">Total</span><span className="cv num">{formatCredits(bd.total)}</span></div>
        </div>
        {billing.free_calls.length > 0 && (
          <p className="muted" style={{ fontSize: 14 }}>
            Free calls: {billing.free_calls.map((f) => `${formatNumber(f.remaining)} ${f.scope}${f.until ? ` until ${formatIsoDay(f.until)}` : ""}`).join(", ")}.
          </p>
        )}
        {billing.perks && (
          <p className="muted" style={{ fontSize: 14 }}>
            Logs kept {billing.perks.log_retention_days} days
            {billing.perks.x402_plan_price ? " · x402 calls at plan price" : ""}
            {billing.perks.sla_percent !== null ? ` · ${billing.perks.sla_percent}% uptime commitment` : ""}
            {billing.perks.services.includes("dedicated_engineer") ? " · dedicated engineer" : ""}.
          </p>
        )}
      </section>

      <div className="cols-auto" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(min(380px, 100%), 1fr))" }}>
        <BillingPanels.Change
          plans={plans.map((p) => ({ id: p.id, name: p.name, credits: p.credits_month, listMonthCents: p.price_usd_month * 100 }))}
          currentPlan={sub?.plan_id ?? null}
          currentBilling={sub?.billing ?? null}
          yearlyHint={yearlyHint}
        />
        <BillingPanels.TopUp options={[topup.min_credits, topup.suggested_credits, topup.suggested_credits * 4].filter((c) => c <= topup.max_credits)} />
      </div>

      <section className="card panel" style={{ padding: 20 }}>
        <div className="panel-head"><h2>Perks <span className="muted" style={{ fontWeight: 400 }}>· {billing.benefits.selected.length} of {billing.benefits.slots}</span></h2><Link href="/app/benefits" className="muted" style={{ fontSize: 13 }}>Change perks</Link></div>
        <div className="chips">
          {billing.benefits.selected.length ? billing.benefits.selected.map((id) => <span key={id} className="chip-s">{benefitName(id)}</span>) : <span className="muted" style={{ fontSize: 14 }}>No perks picked yet.</span>}
        </div>
        <div className="row" style={{ justifyContent: "space-between", gap: 12, borderTop: "1px solid var(--line)", paddingTop: 14, flexWrap: "wrap" }}>
          <div>
            <b style={{ fontWeight: 500 }}>Draws</b>
            <div className="muted" style={{ fontSize: 14 }}>
              {billing.draws.pulls_available} left this month · Legendary within {Math.max(0, billing.draws.legendary_hard_pity - billing.draws.pity)} draws
            </div>
          </div>
          <Link className="btn sm" href="/app/draws">Open draws</Link>
        </div>
      </section>

      <section className="card">
        <div className="tbl-head"><div><h2>Orders</h2><p>Billed by our merchant of record</p></div></div>
        <OrdersTable orders={orders.orders} />
      </section>
    </>
  );
}
