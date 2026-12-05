"use client";

import { useEffect, useRef, useState, useTransition } from "react";
import { cancelSubscription, getQuote, saveCap, startCheckout, startTopup } from "@/app/app/actions";
import type { BillingPeriod, Quote } from "@/lib/api/types";
import { MC_PER_CREDIT, formatCredits } from "@/lib/credits";
import { formatNumber, formatUsd } from "@/lib/pricing";
import { Sheet } from "./Sheet";
import { QuoteSkeleton } from "./Skeleton";

/** `credits` are whole credits a month, from config. */
export type PlanOption = { id: string; name: string; credits: number; listMonthCents: number };

export function PlanChange({ plans, currentPlan, currentBilling, yearlyHint }: { plans: PlanOption[]; currentPlan: string | null; currentBilling: BillingPeriod | null; yearlyHint: string }) {
  const [plan, setPlan] = useState(currentPlan === "lite" ? "pro" : currentPlan === "pro" ? "max" : (plans[1]?.id ?? "pro"));
  const [billing, setBilling] = useState<BillingPeriod>("year");
  const [quote, setQuote] = useState<Quote | null>(null);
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
      if (r.ok) {
        setQuote(r.data);
        setError(null);
      } else {
        setQuote(null);
        setError(r.message);
      }
    });
  }, [plan, billing, open]);

  function pay() {
    startPay(async () => {
      const r = await startCheckout(plan, billing);
      if (r && !r.ok) setError(r.message);
    });
  }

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
        note={<><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4" /></svg>Secure checkout. Billed by our merchant of record.</>}
        footer={
          <>
            {error && quote && <span className="form-error" role="alert">{error}</span>}
            <button type="button" className="btn" onClick={() => setOpen(false)}>Cancel</button>
            <button type="button" className="btn pay-cta" onClick={pay} disabled={!quote || paying || same}>
              {same ? "Current plan" : paying ? "Opening checkout…" : <>Continue<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6" /></svg></>}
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
          {quote ? (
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
    start(async () => {
      const r = await startTopup(credits);
      if (r && !r.ok) setError(r.message);
    });
  }
  return (
    <section className="card panel" style={{ padding: 20 }} aria-labelledby="topup">
      <div>
        <h2 id="topup">Add credits</h2>
        <p className="muted" style={{ fontSize: 13 }}>Prepaid credits never expire. You see the price at checkout.</p>
      </div>
      <div className="form-actions"><button type="button" className="btn dark" onClick={() => { setError(null); setOpen(true); }}>Add credits</button></div>
      <Sheet
        open={open}
        onClose={() => setOpen(false)}
        title="Add credits"
        variant="pay"
        eyebrow="Top-up"
        description="Prepaid credits never expire. You see the price at checkout."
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

/** `cap` and `overageUsed` are millicredits; the cap is edited in whole credits. */
export function CapEditor({ cap, overageUsed }: { cap: number | null; overageUsed: number }) {
  const whole = cap === null ? "" : String(Math.floor(cap / MC_PER_CREDIT));
  const [editing, setEditing] = useState(false);
  const [value, setValue] = useState(whole);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  function save(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = value.replace(/[,\s]/g, "");
    const n = trimmed === "" ? null : Number(trimmed);
    if (n !== null && (!Number.isInteger(n) || n < 0)) {
      setError("Enter a whole number of credits, or leave empty for no cap.");
      return;
    }
    start(async () => {
      const r = await saveCap(n);
      if (r.ok) {
        setEditing(false);
        setError(null);
      } else setError(r.message);
    });
  }
  function edit() {
    setValue(whole);
    setError(null);
    setEditing(true);
  }
  return (
    <section className="card panel" style={{ padding: 20 }}>
      <div className="panel-head">
        <h2>Spending cap</h2>
        <button type="button" className="btn sm" onClick={edit}>Edit cap</button>
      </div>
      <div>
        {cap === null ? <span className="big-fig">No cap</span> : <><span className="big-fig num">{formatCredits(cap)}</span><span className="muted"> credits a month</span></>}
      </div>
      <div className="muted" style={{ fontSize: 14 }}>Overage so far {formatCredits(overageUsed)} credits. Calls stop at the cap.</div>
      <Sheet
        open={editing}
        onClose={() => setEditing(false)}
        title="Spending cap"
        description="Calls stop at the cap. Leave empty for no cap."
        onSubmit={save}
        footer={
          <>
            <button type="button" className="btn sm" onClick={() => setEditing(false)}>Cancel</button>
            <button type="submit" className="btn dark sm" disabled={pending}>{pending ? "Saving…" : "Save"}</button>
          </>
        }
      >
        <div className="field">
          <label htmlFor="cap">Overage cap, in credits a month</label>
          <input id="cap" className="input num" inputMode="numeric" value={value} onChange={(e) => setValue(e.target.value)} placeholder="No cap" autoFocus aria-describedby={error ? "cap-err" : undefined} />
          {error && <span id="cap-err" className="err" role="alert">{error}</span>}
        </div>
      </Sheet>
    </section>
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
