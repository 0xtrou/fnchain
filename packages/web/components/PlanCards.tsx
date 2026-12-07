import Link from "next/link";
import { plans } from "@/lib/config";
import { formatNumber, formatUsd } from "@/lib/pricing";
import { apisLine, decodeCalls, planColors, planTaglines, slaLine } from "@/lib/plan-copy";
import type { SaleVariants } from "@/lib/sale";
import { Check } from "./Icons";
import { PlanYearNote } from "./PlanYearNote";

/**
 * Compact plan cards for the home page. Prices come from config; the yearly line follows the live promotion in the browser (MEM-059).
 * `showSla` adds the uptime line from the plan config; the home page leaves it out and the status page (STATUS_URL) carries uptime.
 */
export function PlanCards({ variants, showSla = true }: { variants: SaleVariants; showSla?: boolean }) {
  return (
    <div className="grid-auto" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(min(300px, 100%), 1fr))", alignItems: "stretch" }}>
      {plans.map((plan) => {
        const popular = Boolean(plan.highlight);
        const slots = plan.benefit_slots;
        const items = [
          `${formatNumber(plan.credits_month)} credits a month`,
          `≈ ${decodeCalls(plan)} decode calls`,
          `${slots} ${slots === 1 ? "perk" : "perks"} and ${plan.gacha_pulls_month} ${plan.gacha_pulls_month === 1 ? "draw" : "draws"} a month`,
          `${formatNumber(plan.rate_limit_rps)} requests per second`,
          apisLine(plan),
          showSla ? slaLine(plan) : null,
        ].filter((x): x is string => Boolean(x));
        return (
          <div key={plan.id} className={`card plan-card${popular ? " pop" : ""}`}>
            <div className="stack" style={{ gap: 6 }}>
              <div className="plan-name">
                <span className="swatch" style={{ background: planColors[plan.id] }} />
                <b style={{ fontWeight: 600, fontSize: 16 }}>{plan.name[0] + plan.name.slice(1).toLowerCase()}</b>
                {plan.highlight && <span className="pop-tag">{plan.highlight}</span>}
              </div>
              <span className="muted" style={{ fontSize: 14 }}>
                {planTaglines[plan.id]}
              </span>
            </div>
            <div className="stack" style={{ gap: 4 }}>
              <span className="num price-big">
                {formatUsd(plan.price_usd_month * 100, { whole: true })}
                <small> / month</small>
              </span>
              <PlanYearNote planId={plan.id} variants={variants} />
            </div>
            <Link className={`btn block${popular ? " dark" : ""}`} href="/signin" prefetch={false}>
              Get {plan.name[0] + plan.name.slice(1).toLowerCase()}
            </Link>
            <ul className="feat-list">
              {items.map((t) => (
                <li key={t}>
                  <Check />
                  <span>{t}</span>
                </li>
              ))}
            </ul>
          </div>
        );
      })}
    </div>
  );
}

