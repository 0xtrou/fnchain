import type { Metadata } from "next";
import Link from "next/link";
import { DayBars } from "@/components/DayBars";
import { TopKeysTable, type SpendRow } from "@/components/tables/UsageTables";
import { withSession } from "@/lib/api";
import { planById } from "@/lib/config";
import { creditsLabel, formatCredits } from "@/lib/credits";
import { formatDay, formatIsoDay, formatNumber, formatTimeUtc } from "@/lib/pricing";
import { failRate, pctChange, splitPeriods, sumDays } from "@/lib/usage";

export const metadata: Metadata = { title: "Overview" };

/** Change against the earlier period; `format` shows the earlier value (credits are millicredits). */
function Delta({ now, before, goodWhenUp, format = formatNumber }: { now: number; before: number; goodWhenUp: boolean; format?: (n: number) => string }) {
  const p = pctChange(now, before);
  if (p === null) return <>No earlier data</>;
  const up = p >= 0;
  return (
    <>
      <b className={up === goodWhenUp ? "up" : "down"}>
        {up ? "▲" : "▼"} {Math.abs(p)}%
      </b>{" "}
      from {format(before)} before
    </>
  );
}

export default async function Overview() {
  const { billing, usage, calls, keys } = await withSession(async (api, t) => {
    const [billing, usage, calls, keys] = await Promise.all([
      api.billing(t),
      api.usage(t, { days: 60, mode: "live" }),
      api.usageCalls(t, { limit: 5, mode: "live" }),
      api.listKeys(t),
    ]);
    return { billing, usage, calls, keys };
  });
  const { current, previous } = splitPeriods(usage.days, 30);
  const now = sumDays(current);
  const before = sumDays(previous);
  const sub = billing.subscription;
  const plan = sub ? planById(sub.plan_id) : null;
  const keyName = (id: string) => keys.keys.find((k) => k.id === id)?.name ?? id;
  const keyPrefix = (id: string) => keys.keys.find((k) => k.id === id)?.prefix;
  const first = current[0];
  const topKeys = [...usage.by_key].sort((a, b) => b.credits - a.credits).slice(0, 5);
  const keyTotal = Math.max(1, ...topKeys.map((k) => k.credits));
  const topKeyRows: SpendRow[] = topKeys.map((k) => ({
    id: k.key_id, label: keyName(k.key_id), sub: keyPrefix(k.key_id) ? `${keyPrefix(k.key_id)}…` : undefined,
    calls: k.calls, credits: k.credits, share: k.credits / keyTotal, docs: false,
  }));

  return (
    <>
      <div className="page-head">
        <div>
          <h1>Overview</h1>
          <p className="muted">Last 30 days{first ? ` · from ${formatDay(new Date(first.date))}` : ""}</p>
        </div>
        <div className="row" style={{ gap: 8 }}>
          <Link className="btn sm" href="/docs">Connect an agent</Link>
          <Link className="btn dark sm" href="/app/billing">Add credits</Link>
        </div>
      </div>

      <section className="card figs m-2col" aria-label="Summary">
        <div className="fig">
          <span className="fl">Credits used</span>
          <span className="fv">{formatCredits(now.credits)}</span>
          <span className="fc"><Delta now={now.credits} before={before.credits} goodWhenUp={false} format={formatCredits} /></span>
        </div>
        <div className="fig">
          <span className="fl">Credits left</span>
          <span className="fv">{formatCredits(billing.balance.total)}</span>
          <span className="fc">
            {plan ? `of ${formatNumber(plan.credits_month)} a month` : "No plan"}
            {sub ? ` · renews ${formatIsoDay(sub.period_end)}` : ""}
          </span>
        </div>
        <div className="fig">
          <span className="fl">Calls</span>
          <span className="fv">{formatNumber(now.calls)}</span>
          <span className="fc"><Delta now={now.calls} before={before.calls} goodWhenUp /></span>
        </div>
        <div className="fig">
          <span className="fl">Failed calls</span>
          <span className="fv">{failRate(now)}</span>
          <span className="fc">{formatNumber(now.failed)} calls · no credits used</span>
        </div>
      </section>

      <section className="card panel">
        <div className="panel-head">
          <h2>Credits used <span className="muted" style={{ fontWeight: 400 }}>· per day, last 30 days</span></h2>
          <Link href="/app/usage" className="muted" style={{ fontSize: 13 }}>Open usage</Link>
        </div>
        <DayBars days={current} />
      </section>

      <div className="two-col">
        <section className="card" style={{ minWidth: 0 }}>
          <div className="tbl-head">
            <div><h2>API keys</h2><p>Credits used by each key</p></div>
            <Link href="/app/keys" className="btn sm">Manage keys</Link>
          </div>
          <TopKeysTable rows={topKeyRows} />
        </section>
        <section className="card" style={{ minWidth: 0 }}>
          <div className="tbl-head">
            <div><h2>Recent calls</h2><p>Last {calls.calls.length} calls from all keys</p></div>
            <Link href="/app/usage#calls" className="btn sm">All calls</Link>
          </div>
          <ul className="calls">
            {calls.calls.map((c) => (
              <li key={c.request_id}>
                <div className="top">
                  <span className="mono">{c.api_id}</span>
                  <span className="faint" style={{ fontSize: 12 }}>{formatTimeUtc(c.ts)} · {keyName(c.key_id)}</span>
                </div>
                {c.status >= 400 ? (
                  <div style={{ fontSize: 14, color: "var(--warn)" }}>Failed with {c.status}. No credits used.</div>
                ) : (
                  <div className="muted" style={{ fontSize: 14 }}>{creditsLabel(c.credits)} · {c.latency_ms} ms</div>
                )}
              </li>
            ))}
            {calls.calls.length === 0 && <li className="muted">No calls yet.</li>}
          </ul>
        </section>
      </div>
    </>
  );
}
