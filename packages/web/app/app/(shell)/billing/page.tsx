import type { Metadata } from "next";
import Link from "next/link";
import { BillingPanels } from "./panels";
import { withSession } from "@/lib/api";
import { annual, plans, planById, topup } from "@/lib/config";
import { formatCredits, toMc } from "@/lib/credits";
import { benefitName } from "@/lib/labels";
import { formatDay, formatIsoDay, formatNumber, formatUsd, planPrice } from "@/lib/pricing";
import { currentSale } from "@/lib/sale";

export const metadata: Metadata = { title: "Billing" };

export default async function BillingPage({ searchParams }: { searchParams: Promise<{ order?: string }> }) {
  const sp = await searchParams;
  const { billing, orders } = await withSession(async (api, t) => {
    const [billing, orders] = await Promise.all([api.billing(t), api.orders(t)]);
    return { billing, orders };
  }, "/app/billing");
  const { sale } = await currentSale();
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
          <div><span className="fl">Prepaid</span><span className="cv num">{formatCredits(bd.prepaid)}</span><span className="fc">never expire</span></div>
          <div><span className="fl">Total</span><span className="cv num">{formatCredits(bd.total)}</span></div>
        </div>
        {billing.free_calls.length > 0 && (
          <p className="muted" style={{ fontSize: 14 }}>
            Free calls: {billing.free_calls.map((f) => `${formatNumber(f.remaining)} ${f.scope}${f.until ? ` until ${formatIsoDay(f.until)}` : ""}`).join(", ")}.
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
        <div className="tbl-scroll">
          <table className="tbl">
            <thead><tr><th>Date</th><th>Description</th><th className="r">Amount</th><th>Status</th></tr></thead>
            <tbody>
              {orders.orders.map((o) => (
                <tr key={o.id}>
                  <td>{formatDay(new Date(o.created_at), true)}</td>
                  <td>
                    {o.kind === "topup" ? `Top-up · ${formatCredits(o.credits ?? 0)} credits` : `${(o.plan_id ?? "").toUpperCase()} · ${o.billing === "year" ? "yearly" : "monthly"}`}
                    <div className="sub mono">{o.id}</div>
                  </td>
                  <td className="r">{formatUsd(o.total_usd_cents)}</td>
                  <td><span className={o.status === "paid" ? "badge ok" : o.status === "failed" ? "badge bad" : "badge warn"}>{o.status === "paid" ? "Paid" : o.status === "failed" ? "Failed" : "Pending"}</span></td>
                </tr>
              ))}
              {orders.orders.length === 0 && <tr><td colSpan={4} className="muted">No orders yet.</td></tr>}
            </tbody>
          </table>
        </div>
      </section>
    </>
  );
}
