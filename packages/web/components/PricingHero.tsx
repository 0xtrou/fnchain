"use client";

import Link from "next/link";
import { useState, useSyncExternalStore } from "react";
import type { SaleVariants } from "@/lib/sale";
import { useSaleState } from "@/lib/use-sale";
import { Check } from "./Icons";

export type HeroPlan = {
  id: string;
  name: string;
  tagline: string;
  color: string;
  popular: boolean;
  highlight?: string;
  credits: string;
  calls: string;
  monthItems: string[];
  yearItems: string[];
  limits: string[];
};
const usd = (cents: number) =>
  (cents / 100).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });

// One tick a second from the visitor's clock. The server render has no clock (0), so the digits show a dash
// until the browser takes over; a prerendered page never carries a stale countdown.
const tickSubscribe = (notify: () => void) => {
  const id = setInterval(notify, 1000);
  return () => clearInterval(id);
};
const tickNow = () => Math.floor(Date.now() / 1000) * 1000;

function Clock({ endsAt }: { endsAt: string }) {
  const now = useSyncExternalStore(tickSubscribe, tickNow, () => 0);
  const left = Math.max(0, Date.parse(endsAt) - now);
  const ready = now > 0;
  const pad = (n: number) => String(n).padStart(2, "0");
  const parts: [number, string][] = [
    [Math.floor(left / 864e5), "days"],
    [Math.floor(left / 36e5) % 24, "hours"],
    [Math.floor(left / 6e4) % 60, "min"],
    [Math.floor(left / 1e3) % 60, "sec"],
  ];
  return (
    <div role="timer" aria-label="Time left in the sale" className="clock">
      {parts.map(([v, l]) => (
        <span key={l}>
          <b className="num">{ready ? pad(v) : "--"}</b>
          <span>{l}</span>
        </span>
      ))}
    </div>
  );
}

export function PricingHero({ plans, variants, summary }: { plans: HeroPlan[]; variants: SaleVariants; summary: string }) {
  const [yearly, setYearly] = useState(true);
  const { sale, prices } = useSaleState(variants);
  const standardYearPct = prices[0]?.year.percent_off ?? 0;
  return (
    <section className="price-dark">
      <div className="wrap price-hero">
        <h1>Pricing</h1>
        <p className="price-sum">{summary}</p>

        {sale && (
          <div className="sale-box">
            <div className="stack" style={{ gap: 4 }}>
              <span className="sale-kicker">
                {sale.promo.name} · ends {sale.endLabelYear}
              </span>
              <span className="sale-title">
                <em>{sale.yearlyPct}% off</em> yearly, <em>{sale.monthlyPct}% off</em> monthly
              </span>
              <span className="sale-sub">
                New plans and upgrades. Yearly also adds 1 perk and 2× draws. Monthly price applies for the first {sale.monthlyMonths} months.
              </span>
            </div>
            <div className="row" style={{ gap: 16, flexWrap: "wrap" }}>
              <Clock endsAt={sale.endsAt} />
              <button type="button" className="btn brand" onClick={() => setYearly(true)}>
                Get {sale.yearlyPct}% off
              </button>
            </div>
          </div>
        )}

        <div className="price-controls">
          <a className="lnk" href="#compare">
            Compare plans ›
          </a>
          <div role="group" aria-label="Billing period" className="seg">
            <button type="button" className={yearly ? "tg on" : "tg"} onClick={() => setYearly(true)} aria-pressed={yearly}>
              Yearly <span className="tgb brand">{sale ? sale.yearlyPct : standardYearPct}% off</span>
            </button>
            <button type="button" className={yearly ? "tg" : "tg on"} onClick={() => setYearly(false)} aria-pressed={!yearly}>
              Monthly {sale && <span className="tgb amber">{sale.monthlyPct}% off</span>}
            </button>
          </div>
          <div className="row" style={{ gap: 8 }}>
            <a className="lnk" href="#faq">
              FAQ ›
            </a>
            <a className="lnk" href="#credits">
              Credits ›
            </a>
          </div>
        </div>

        <div className="pc-grid">
          {plans.map((p) => {
            const own = prices.find((x) => x.id === p.id)!;
            const price = yearly ? own.year : own.month;
            const [whole, cents] = usd(price.per_month_cents).split(".");
            const items = yearly ? p.yearItems : p.monthItems;
            const showOff = price.percent_off > 0;
            return (
              <div key={p.id} className={p.popular ? "pc-wrap pop" : "pc-wrap"}>
                {p.popular && <div className="pc-pop">{p.highlight}</div>}
                <div className="pc" style={p.popular ? { borderColor: "#141414" } : undefined}>
                  {showOff && <span className="rib">{price.percent_off}% off</span>}
                  <div>
                    <div className="pc-name" style={{ color: p.color }}>
                      {p.name[0] + p.name.slice(1).toLowerCase()}
                    </div>
                    <div className="pc-tag" style={{ color: p.id === "lite" ? "#A3A3A3" : p.color }}>
                      {p.tagline}
                    </div>
                  </div>
                  <div className="pc-price">
                    <span className="was" style={{ visibility: showOff ? "visible" : "hidden" }}>
                      ${usd(price.list_cents / (yearly ? 12 : 1))}
                    </span>
                    <span>
                      <span className="cur">$</span>
                      <span className="num big-n">{whole}</span>
                      <span className="cur">.{cents}</span>
                      <span className="per"> / month</span>
                    </span>
                    <span className="billed">
                      {yearly
                        ? `Billed $${usd(price.total_cents)} ${sale ? "for the first year" : "a year"}`
                        : sale
                          ? `For ${sale.monthlyMonths} months, then $${usd(own.month.list_cents)} / month`
                          : "Billed monthly"}
                    </span>
                  </div>
                  <Link className="cta" href="/signin" prefetch={false}>
                    Get {p.name[0] + p.name.slice(1).toLowerCase()}
                  </Link>
                  <div className="stack" style={{ gap: 10 }}>
                    <span className="sec">Credits</span>
                    <div className="it">
                      <Check />
                      <span>
                        <span className="bigc" style={{ color: p.color }}>
                          {p.credits}
                        </span>{" "}
                        monthly credits ≈ {p.calls} decode calls
                        <br />
                        <span className="tag">Shared across API and MCP</span>
                      </span>
                    </div>
                    <span className="sec">Each month</span>
                    {items.map((i) => (
                      <div className="it" key={i}>
                        <Check />
                        <span>{i}</span>
                      </div>
                    ))}
                    <span className="sec">Limits and APIs</span>
                    {p.limits.map((i) => (
                      <div className="it" key={i}>
                        <Check />
                        <span>{i}</span>
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}
