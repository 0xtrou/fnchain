import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { PricingHero, type HeroPlan } from "@/components/PricingHero";
import { Check } from "@/components/Icons";
import { annual, catalog, legendaryHardPity, plans, rarities, rewards, tiers, creditReferenceUsdCents } from "@/lib/config";
import { guaranteeLabels, rarityName, rewardName, tierName } from "@/lib/labels";
import { apisLine, decodeCalls, perkLine, planColors, planTaglines, slaLine } from "@/lib/plan-copy";
import { formatNumber, formatUsd } from "@/lib/pricing";
import { currentSale, planPrices } from "@/lib/sale";

export const metadata: Metadata = pageMetadata({
  title: "Pricing",
  description: "Three plans with monthly credits, perks and draws. Credits are charged only when a call succeeds, and failed calls are free.",
  path: "/pricing",
});

const cap = (s: string) => s[0] + s.slice(1).toLowerCase();

export default async function PricingPage() {
  const { now, sale } = await currentSale();
  const prices = planPrices(sale);

  const heroPlans: HeroPlan[] = plans.map((p) => {
    const price = prices.find((x) => x.id === p.id)!;
    const m = perkLine(p, "month");
    const y = perkLine(p, "year");
    const sla = slaLine(p) ?? `Overage ${formatUsd(p.overage_usd_per_thousand_credits * 100, { whole: true })} per 1,000 credits`;
    return {
      id: p.id,
      name: p.name,
      tagline: planTaglines[p.id]!,
      color: p.id === "lite" ? "#FAFAFA" : planColors[p.id]!,
      popular: Boolean(p.highlight),
      highlight: p.highlight,
      month: price.month,
      year: price.year,
      credits: formatNumber(p.credits_month),
      calls: decodeCalls(p),
      monthItems: [m.perks, m.draws, "Agent spend limits and payment links"],
      yearItems: [y.perks, y.draws, "Agent spend limits and payment links"],
      limits: [`${formatNumber(p.rate_limit_rps)} requests per second`, apisLine(p), sla],
    };
  });

  const exampleFor = (tier: string) => catalog.find((a) => a.credit_tier === tier)?.id ?? null;
  const per = (p: (typeof plans)[number]) => ({
    perks: p.benefit_slots,
    draws: p.gacha_pulls_month,
    g: p.gacha_monthly_guarantee ? guaranteeLabels[p.gacha_monthly_guarantee] : null,
  });

  return (
    <>
      <PricingHero
        plans={heroPlans}
        nowMs={now.getTime()}
        sale={
          sale && {
            name: sale.promo.name,
            yearlyPct: sale.yearlyPct,
            monthlyPct: sale.monthlyPct,
            monthlyMonths: sale.monthlyMonths,
            endsAt: sale.endsAt,
            endLabelYear: sale.endLabelYear,
          }
        }
      />

      <section id="compare" className="wrap" style={{ paddingTop: 72, paddingBottom: 56, display: "flex", flexDirection: "column", gap: 24 }}>
        <h2 className="h2">Compare plans</h2>
        <div className="card" style={{ overflowX: "auto" }}>
          <table className="cmp">
            <colgroup>
              <col style={{ width: "31%" }} />
              <col style={{ width: "23%" }} />
              <col style={{ width: "23%" }} />
              <col style={{ width: "23%" }} />
            </colgroup>
            <thead>
              <tr>
                <th scope="col" style={{ verticalAlign: "bottom" }}>
                  <span className="muted" style={{ fontWeight: 400, fontSize: 13 }}>
                    All prices in USD.
                  </span>
                </th>
                {plans.map((p) => (
                  <th key={p.id} scope="col" className={p.highlight ? "p" : undefined}>
                    <div className="stack" style={{ gap: 12 }}>
                      <div className="plan-name">
                        <span className="swatch" style={{ background: planColors[p.id] }} />
                        <span style={{ fontSize: 16, fontWeight: 600, color: "var(--ink)" }}>{cap(p.name)}</span>
                        {p.highlight && <span className="pop-tag">{p.highlight}</span>}
                      </div>
                      <span className="muted" style={{ fontWeight: 400, fontSize: 13 }}>
                        {planTaglines[p.id]}
                      </span>
                      <Link className={`btn sm${p.highlight ? " dark" : ""}`} href="/signin" prefetch={false} style={{ alignSelf: "flex-start" }}>
                        Get {cap(p.name)}
                      </Link>
                    </div>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              <tr className="grp"><th scope="colgroup">Usage</th><td /><td className="p" /><td /></tr>
              <Row label="Monthly credits" cells={plans.map((p) => <span key={p.id} className="num">{formatNumber(p.credits_month)}</span>)} />
              <Row label="Overage per 1,000 credits" cells={plans.map((p) => <span key={p.id} className="num">{formatUsd(p.overage_usd_per_thousand_credits * 100)}</span>)} />
              <Row label="Requests per second" cells={plans.map((p) => <span key={p.id} className="num">{formatNumber(p.rate_limit_rps)}</span>)} />
              <tr className="grp"><th scope="colgroup">APIs and tools</th><td /><td className="p" /><td /></tr>
              <Row label="Instant, light and document APIs" cells={plans.map((p) => <Yes key={p.id} />)} />
              <Row
                label="Heavy, container and GPU jobs"
                cells={plans.map((p) =>
                  p.tiers_allowed.includes("heavy") ? (
                    <span key={p.id}><Yes />{p.priority_queue && <span className="muted" style={{ marginLeft: 6 }}>Priority queue</span>}</span>
                  ) : (
                    <span key={p.id} className="no" aria-label="Not included">—</span>
                  ),
                )}
              />
              <Row label="MCP server" cells={plans.map((p) => <Yes key={p.id} />)} />
              <Row label="Agent spend limits and payment links" cells={plans.map((p) => <Yes key={p.id} />)} />
              <tr className="grp"><th scope="colgroup">Perks and draws</th><td /><td className="p" /><td /></tr>
              <Row label="Perks each month" cells={plans.map((p) => <span key={p.id} className="num">{per(p).perks}</span>)} />
              <Row
                label="Draws each month"
                cells={plans.map((p) => (
                  <span key={p.id}>
                    <span className="num">{per(p).draws}</span>
                    {per(p).g && <span className="muted"> · {per(p).g?.replace("at least one", "at least one")}</span>}
                  </span>
                ))}
              />
              <Row label="Yearly adds" cells={plans.map((p) => <span key={p.id} className="muted">+{annual.extra_benefit_slots} perk, {annual.gacha_pulls_multiplier}× draws</span>)} />
              <tr className="grp"><th scope="colgroup">Reliability</th><td /><td className="p" /><td /></tr>
              <Row
                label="Uptime SLA"
                cells={plans.map((p) =>
                  p.sla ? <span key={p.id} className="num">{p.sla}%</span> : <span key={p.id} className="no" aria-label="Not included">—</span>,
                )}
              />
            </tbody>
          </table>
        </div>
      </section>

      <section id="credits" className="wrap" style={{ paddingBottom: 56, display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(min(420px, 100%), 1fr))", gap: 20, alignItems: "start" }}>
        <div className="card" style={{ overflow: "hidden" }}>
          <div style={{ padding: "24px 24px 16px" }} className="stack">
            <h3 className="h3">Credits per call</h3>
            <p className="muted" style={{ fontSize: 14 }}>Charged only when a call succeeds. 1 credit is {formatUsd(creditReferenceUsdCents)}.</p>
          </div>
          <table className="lt">
            <colgroup><col style={{ width: "30%" }} /><col /><col style={{ width: "22%" }} /></colgroup>
            <thead><tr><th>Tier</th><th>Example</th><th className="r">Credits</th></tr></thead>
            <tbody>
              {tiers.map((t) => (
                <tr key={t.id}>
                  <td style={{ fontWeight: 500 }}>{tierName(t.id)}</td>
                  <td><span className="mono muted" style={{ wordBreak: "break-all" }}>{exampleFor(t.id) ?? "—"}</span></td>
                  <td className="r">{t.credits === null ? "Quoted" : t.credits}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="card" style={{ overflow: "hidden" }}>
          <div style={{ padding: "24px 24px 16px", display: "flex", justifyContent: "space-between", gap: 16, alignItems: "flex-start" }}>
            <div className="stack" style={{ gap: 4 }}>
              <h3 className="h3">Monthly draws</h3>
              <p className="muted" style={{ fontSize: 14 }}>
                {plans.map((p) => `${cap(p.name)} ${p.gacha_pulls_month}`).join(", ")} a month. Legendary within {legendaryHardPity} draws.
              </p>
            </div>
            <Link href="/app/draws" style={{ fontSize: 14, fontWeight: 500, whiteSpace: "nowrap" }}>See all rewards ›</Link>
          </div>
          <table className="lt">
            <colgroup><col style={{ width: "30%" }} /><col /><col style={{ width: "30%" }} /></colgroup>
            <thead><tr><th>Rarity</th><th>Example reward</th><th className="r">Chance</th></tr></thead>
            <tbody>
              {rarities.map((r) => {
                const example = rewards.find((x) => x.rarity === r.id);
                return (
                  <tr key={r.id}>
                    <td style={{ fontWeight: 500 }}><span className="rar-dot" style={{ background: r.color }} />{rarityName(r.id)}</td>
                    <td className="muted">{example ? rewardName(example.id) : ""}</td>
                    <td className="r">
                      <div className="row" style={{ justifyContent: "flex-end", gap: 10 }}>
                        <span className="odds-bar"><span style={{ width: `${r.weight}%`, background: r.color }} /></span>
                        <span style={{ width: 32 }}>{r.weight}%</span>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </section>

      <section id="faq" className="wrap faq" style={{ paddingBottom: 96, display: "flex", flexDirection: "column", gap: 16, maxWidth: 840 }}>
        <h2 className="h2">Questions</h2>
        {sale && (
          <details className="card">
            <summary>How does the {sale.promo.name.toLowerCase()} work?</summary>
            <p>
              Until {sale.endLabelYear}, new plans and upgrades get {sale.yearlyPct}% off the first year when paid yearly, or {sale.monthlyPct}% off the first{" "}
              {sale.monthlyMonths} months when paid monthly. After that, the regular price applies.
            </p>
          </details>
        )}
        <details className="card"><summary>What happens when I run out of credits?</summary><p>Calls continue at the overage rate up to the spending cap you set. Your agent can also send you a payment link to top up.</p></details>
        <details className="card"><summary>Which payment methods do you accept?</summary><p>Cards, through our payment partner Polar.</p></details>
        <details className="card"><summary>Can I change plans?</summary><p>Upgrades apply now and are prorated. Downgrades apply at the end of the period.</p></details>
      </section>
    </>
  );
}

function Row({ label, cells }: { label: string; cells: React.ReactNode[] }) {
  return (
    <tr>
      <th scope="row">{label}</th>
      {cells.map((c, i) => (
        <td key={i} className={i === 1 ? "p" : undefined}>{c}</td>
      ))}
    </tr>
  );
}

function Yes() {
  return (
    <span role="img" aria-label="Included" style={{ display: "inline-flex", verticalAlign: "middle" }}>
      <Check />
    </span>
  );
}
