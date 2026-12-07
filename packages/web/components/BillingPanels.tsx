"use client";

import { useEffect, useRef, useState, useTransition } from "react";
import { cancelScheduledChange, cancelSubscription, changePlan, getPlanChangeQuote, getQuote, startCheckout, startTopup } from "@/app/app/actions";
import type { BillingPeriod, PlanChangeQuote, Quote } from "@/lib/api/types";
import { track } from "@/lib/analytics/client";
import { formatCredits } from "@/lib/credits";
import { formatIsoDay, formatNumber, formatUsd } from "@/lib/pricing";
import { Sheet } from "./Sheet";
import { QuoteSkeleton } from "./Skeleton";

/** `credits` are whole credits a month, from config. */
export type PlanOption = { id: string; name: string; credits: number; listMonthCents: number };

const planName = (id: string) => id.charAt(0).toUpperCase() + id.slice(1);

/** What a plan change does, in one line: the charge today, or when a downgrade starts. */
function changeSummary(q: PlanChangeQuote): string {
  if (q.direction === "downgrade") return `Switches to ${planName(q.plan_id)} on ${formatIsoDay(q.applies_at)}. No charge today.`;
  if (q.new_period) return `Upgrade now: pay ${formatUsd(q.charge_usd_cents)} today. A new yearly period starts today.`;
  return `Upgrade now: pay ${formatUsd(q.charge_usd_cents)} today, +${formatCredits(q.extra_credits)} credits this period.`;
}

export function PlanChange({ plans, currentPlan, currentBilling, yearlyHint }: { plans: PlanOption[]; currentPlan: string | null; currentBilling: BillingPeriod | null; yearlyHint: string }) {
  const [plan, setPlan] = useState(currentPlan === "lite" ? "pro" : currentPlan === "pro" ? "max" : (plans[1]?.id ?? "pro"));
  const [billing, setBilling] = useState<BillingPeriod>(currentBilling ?? "year");
  const [quote, setQuote] = useState<Quote | null>(null);
  const [change, setChange] = useState<PlanChangeQuote | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, startQuote] = useTransition();
  const [paying, startPay] = useTransition();
  const [open, setOpen] = useState(false);
  const same = plan === currentPlan && billing === currentBilling;
  const title = currentPlan ? "Change plan" : "Choose a plan";

  useEffect(() => {
    if (!open) return;
    startQuote(async () => {
      const r = await getQuote(plan, billing);
      // A subscriber changes the subscription they have: show what it costs today.
      const c = currentPlan && !same ? await getPlanChangeQuote(plan, billing) : null;
      if (r.ok && (!c || c.ok)) {
        setQuote(r.data);
        setChange(c && c.ok ? c.data : null);
        setError(null);
      } else {
        setQuote(null);
        setChange(null);
        setError(!r.ok ? r.message : c && !c.ok ? c.message : null);
      }
    });
  }, [plan, billing, open, currentPlan, same]);

  function pay() {
    track("plan_checkout_started", { plan_id: plan, billing });
    startPay(async () => {
      if (currentPlan) {
        const r = await changePlan(plan, billing);
        if (r.ok) setOpen(false);
        else setError(r.message);
        return;
      }
      const r = await startCheckout(plan, billing);
      if (r && !r.ok) setError(r.message);
    });
  }
  const cta = same ? "Current plan" : paying ? (currentPlan ? "Changing plan…" : "Opening checkout…") : change?.direction === "upgrade" ? "Upgrade now" : change ? "Schedule change" : null;

  return (
    <section className="card panel" style={{ padding: 20 }} aria-labelledby="change-plan">
      <div>
        <h2 id="change-plan">{title}</h2>
        <p className="muted" style={{ fontSize: 13 }}>{currentPlan ? "Move to another plan or billing period. You see the price before you pay." : "Pick a plan and a billing period. You see the price before you pay."}</p>
      </div>
      <div className="form-actions"><button type="button" className="btn dark" onClick={() => setOpen(true)}>{title}</button></div>
      <Sheet
        open={open}
        onClose={() => setOpen(false)}
        title={title}
        variant="pay"
        eyebrow={currentPlan ? `Now on ${currentPlan.charAt(0).toUpperCase()}${currentPlan.slice(1)}` : "Plans"}
        description={billing === "year" ? yearlyHint : "Billed every month."}
        note={<><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4" /></svg>{currentPlan ? "Charged to your saved card. Billed by our merchant of record." : "Secure checkout. Billed by our merchant of record."}</>}
        footer={
          <>
            {error && quote && <span className="form-error" role="alert">{error}</span>}
            <button type="button" className="btn" onClick={() => setOpen(false)}>Cancel</button>
            <button type="button" className="btn pay-cta" onClick={pay} disabled={!quote || paying || same}>
              {cta ?? <>Continue<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6" /></svg></>}
            </button>
          </>
        }
      >
        <div className="seg-l" role="group" aria-label="Billing period" style={{ alignSelf: "flex-start" }}>
          <button type="button" aria-pressed={billing === "year"} onClick={() => setBilling("year")}>Yearly</button>
          <button type="button" aria-pressed={billing === "month"} onClick={() => setBilling("month")}>Monthly</button>
        </div>
        <div role="group" aria-label="Plan" className="plan-pick">
          {plans.map((p) => (
            <button key={p.id} type="button" className="opt" aria-pressed={plan === p.id} onClick={() => setPlan(p.id)}>
              <span className="dot" />
              <span className="stack">
                <b style={{ fontWeight: 500, fontSize: 14 }}>{p.name[0] + p.name.slice(1).toLowerCase()}</b>
                <span className="muted" style={{ fontSize: 13 }}>{formatNumber(p.credits)} credits a month</span>
              </span>
            </button>
          ))}
        </div>
        <div className="quote" aria-live="polite" aria-busy={loading}>
          {change ? (
            <>
              <div className="line total"><span>{changeSummary(change)}</span></div>
              {change.direction === "upgrade" && !change.new_period && (
                <div className="line"><span className="muted">Your renewal date stays {formatIsoDay(change.period_end)}.</span></div>
              )}
              {change.resumes_plan && <div className="line"><span className="muted">Your plan will renew again.</span></div>}
            </>
          ) : quote ? (
            <>
              <div className="line"><span className="muted">{billing === "year" ? "Yearly list price" : "Monthly list price"}</span><span className="num">{formatUsd(quote.list_usd_cents)}</span></div>
              {quote.discount_usd_cents > 0 && (
                <div className="line">
                  <span className="muted">{quote.promotion_id ? `Sale discount${quote.promotion_months && billing === "month" ? `, first ${quote.promotion_months} months` : ""}` : "Yearly discount"}</span>
                  <span className="num">−{formatUsd(quote.discount_usd_cents)}</span>
                </div>
              )}
              <div className="line total">
                <span className="row" style={{ gap: 8, alignItems: "center" }}>
                  Total today
                  {quote.discount_usd_cents > 0 && <span className="save-pill">Save {formatUsd(quote.discount_usd_cents)}</span>}
                </span>
                <span key={quote.total_usd_cents} className="num">{formatUsd(quote.total_usd_cents)}</span>
              </div>
            </>
          ) : (
            error ? <span className="muted">{error}</span> : <QuoteSkeleton />
          )}
        </div>
      </Sheet>
    </section>
  );
}

/** `options` are whole credits, from the top-up config. */
export function TopUp({ options }: { options: number[] }) {
  const [credits, setCredits] = useState(options[0] ?? 0);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  function go() {
    track("topup_started");
    start(async () => {
      const r = await startTopup(credits);
      if (r && !r.ok) setError(r.message);
    });
  }
  return (
    <section className="card panel" style={{ padding: 20 }} aria-labelledby="topup">
      <div>
        <h2 id="topup">Add credits</h2>
        <p className="muted" style={{ fontSize: 13 }}>Prepaid credits have no expiry. The price shows at checkout.</p>
      </div>
      <div className="form-actions"><button type="button" className="btn dark" onClick={() => { setError(null); setOpen(true); }}>Add credits</button></div>
      <Sheet
        open={open}
        onClose={() => setOpen(false)}
        title="Add credits"
        variant="pay"
        eyebrow="Top-up"
        description="Prepaid credits have no expiry. The price shows at checkout."
        note={<><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4" /></svg>Secure checkout. Billed by our merchant of record.</>}
        footer={
          <>
            {error && <span className="form-error" role="alert">{error}</span>}
            <button type="button" className="btn" onClick={() => setOpen(false)}>Cancel</button>
            <button type="button" className="btn pay-cta" onClick={go} disabled={pending}>{pending ? "Opening checkout…" : <>Continue<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6" /></svg></>}</button>
          </>
        }
      >
        <div role="group" aria-label="Amount" className="plan-pick">
          {options.map((o) => (
            <button key={o} type="button" className="opt" aria-pressed={credits === o} onClick={() => setCredits(o)}>
              <span className="dot" />
              <b style={{ fontWeight: 500, fontSize: 14 }} className="num">{formatNumber(o)} credits</b>
            </button>
          ))}
        </div>
      </Sheet>
    </section>
  );
}

/** A downgrade waiting for the renewal, with a way to keep the current plan. */
export function ScheduledChange({ planId, from }: { planId: string; from: string }) {
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  return (
    <div className="row" style={{ gap: 8, flexWrap: "wrap", fontSize: 14 }}>
      <span>Switches to {planName(planId)} on {formatIsoDay(from)}.</span>
      <button
        type="button"
        className="btn sm"
        disabled={pending}
        onClick={() =>
          start(async () => {
            const r = await cancelScheduledChange();
            if (!r.ok) setError(r.message);
          })
        }
      >
        {pending ? "Keeping plan…" : "Keep current plan"}
      </button>
      {error && <span className="form-error" role="alert">{error}</span>}
    </div>
  );
}

export function CancelButton({ cancelAtEnd, periodEnd }: { cancelAtEnd: boolean; periodEnd: string }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  if (cancelAtEnd) return <p className="muted" style={{ fontSize: 14 }}>Your plan ends on {periodEnd}. It will not renew.</p>;
  return (
    <>
      <button type="button" className="btn sm danger" onClick={() => ref.current?.showModal()}>Cancel plan</button>
      <dialog ref={ref} className="modal" aria-labelledby="cancel-title">
        <h2 id="cancel-title">Cancel your plan?</h2>
        <p className="muted" style={{ marginTop: 8 }}>You keep your credits and perks until {periodEnd}. The plan will not renew.</p>
        {error && <p className="form-error" role="alert" style={{ marginTop: 8 }}>{error}</p>}
        <div className="actions">
          <button type="button" className="btn sm" autoFocus onClick={() => ref.current?.close()}>Keep plan</button>
          <button
            type="button"
            className="btn sm dark danger-solid"
            disabled={pending}
            onClick={() =>
              start(async () => {
                const r = await cancelSubscription();
                if (r.ok) ref.current?.close();
                else setError(r.message);
              })
            }
          >
            Cancel plan
          </button>
        </div>
      </dialog>
    </>
  );
}
