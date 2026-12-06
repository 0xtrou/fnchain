import type { Metadata } from "next";
import Link from "next/link";
import { DayBars } from "@/components/DayBars";
import { withSession } from "@/lib/api";
import { apiById } from "@/lib/config";
import { formatCredits } from "@/lib/credits";
import { formatDay, formatNumber, formatTimeUtc } from "@/lib/pricing";
import { failRate } from "@/lib/usage";

export const metadata: Metadata = { title: "Usage" };

const RANGES = [7, 30, 60];

export default async function UsagePage({ searchParams }: { searchParams: Promise<{ days?: string; mode?: string }> }) {
  const sp = await searchParams;
  const days = RANGES.includes(Number(sp.days)) ? Number(sp.days) : 30;
  const mode = sp.mode === "test" ? "test" : "live";
  const { usage, calls, keys } = await withSession(async (api, t) => {
    const [usage, calls, keys] = await Promise.all([api.usage(t, { days, mode }), api.usageCalls(t, { limit: 50, mode }), api.listKeys(t)]);
    return { usage, calls, keys };
  }, "/app/usage");
  const keyName = (id: string) => keys.keys.find((k) => k.id === id)?.name ?? id;
  const href = (d: number, m: string) => `/app/usage?days=${d}&mode=${m}`;
  const byApi = [...usage.by_api].sort((a, b) => b.credits - a.credits);
  const byKey = [...usage.by_key].sort((a, b) => b.credits - a.credits);
  const maxApi = Math.max(1, ...byApi.map((a) => a.credits));
  const maxKey = Math.max(1, ...byKey.map((a) => a.credits));
  const recentDays = [...usage.days].reverse().slice(0, 14);

  return (
    <>
      <div className="page-head">
        <div><h1>Usage</h1><p>Appears about a minute after the call.</p></div>
        <div className="row" style={{ gap: 12, flexWrap: "wrap" }}>
          <nav className="tabs-link" aria-label="Mode">
            {(["live", "test"] as const).map((m) => (
              <Link key={m} href={href(days, m)} aria-current={mode === m ? "true" : undefined}>{m === "live" ? "Live" : "Test"}</Link>
            ))}
          </nav>
          <nav className="tabs-link" aria-label="Range">
            {RANGES.map((d) => (
              <Link key={d} href={href(d, mode)} aria-current={days === d ? "true" : undefined}>{d} days</Link>
            ))}
          </nav>
        </div>
      </div>

      <section className="card figs m-2col" aria-label="Totals">
        <div className="fig"><span className="fl">Credits used</span><span className="fv">{formatCredits(usage.totals.credits)}</span></div>
        <div className="fig"><span className="fl">Calls</span><span className="fv">{formatNumber(usage.totals.calls)}</span></div>
        <div className="fig"><span className="fl">Failed calls</span><span className="fv">{formatNumber(usage.totals.failed)}</span><span className="fc">{failRate(usage.totals)} · no credits used</span></div>
        <div className="fig"><span className="fl">Average per day</span><span className="fv">{formatCredits(Math.round(usage.totals.credits / Math.max(1, usage.days.length)))}</span><span className="fc">credits</span></div>
      </section>

      <section className="card panel">
        <div className="panel-head"><h2>Credits used <span className="muted" style={{ fontWeight: 400 }}>· per day, last {days} days</span></h2></div>
        <DayBars days={usage.days} />
      </section>

      <div className="two-col">
        <section className="card" style={{ minWidth: 0 }}>
          <div className="tbl-head"><div><h2>By API</h2><p>Where the credits went</p></div></div>
          <div className="tbl-scroll">
            <table className="tbl">
              <thead><tr><th>API</th><th className="r">Calls</th><th>Credits</th></tr></thead>
              <tbody>
                {byApi.map((a) => (
                  <tr key={a.api_id}>
                    <td>{apiById(a.api_id) ? <Link href={`/docs/api/${a.api_id}`} className="mono">{a.api_id}</Link> : <span className="mono">{a.api_id}</span>}</td>
                    <td className="r">{formatNumber(a.calls)}</td>
                    <td><div className="row" style={{ gap: 10 }}><span className="meter"><span style={{ width: `${(a.credits / maxApi) * 100}%` }} /></span><span className="num">{formatCredits(a.credits)}</span></div></td>
                  </tr>
                ))}
                {byApi.length === 0 && <tr><td colSpan={3} className="muted">No calls in this range.</td></tr>}
              </tbody>
            </table>
          </div>
        </section>
        <section className="card" style={{ minWidth: 0 }}>
          <div className="tbl-head"><div><h2>By key</h2><p>Credits used by each key</p></div></div>
          <div className="tbl-scroll">
            <table className="tbl">
              <thead><tr><th>Key</th><th className="r">Calls</th><th>Credits</th></tr></thead>
              <tbody>
                {byKey.map((k) => (
                  <tr key={k.key_id}>
                    <td><b style={{ fontWeight: 500 }}>{keyName(k.key_id)}</b></td>
                    <td className="r">{formatNumber(k.calls)}</td>
                    <td><div className="row" style={{ gap: 10 }}><span className="meter"><span style={{ width: `${(k.credits / maxKey) * 100}%` }} /></span><span className="num">{formatCredits(k.credits)}</span></div></td>
                  </tr>
                ))}
                {byKey.length === 0 && <tr><td colSpan={3} className="muted">No calls in this range.</td></tr>}
              </tbody>
            </table>
          </div>
        </section>
      </div>

      <section className="card">
        <div className="tbl-head"><div><h2>By day</h2><p>Last 14 days</p></div></div>
        <div className="tbl-scroll">
          <table className="tbl">
            <thead><tr><th>Date</th><th className="r">Calls</th><th className="r">Failed</th><th className="r">Credits</th></tr></thead>
            <tbody>
              {recentDays.map((d) => (
                <tr key={d.date}><td>{formatDay(new Date(d.date), true)}</td><td className="r">{formatNumber(d.calls)}</td><td className="r">{formatNumber(d.failed)}</td><td className="r">{formatCredits(d.credits)}</td></tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <section className="card" id="calls">
        <div className="tbl-head"><div><h2>Recent calls</h2><p>Last {calls.calls.length} calls</p></div></div>
        <div className="tbl-scroll">
          <table className="tbl">
            <thead><tr><th>Time</th><th>API</th><th>Key</th><th>Status</th><th className="r">Credits</th><th className="r">Latency</th></tr></thead>
            <tbody>
              {calls.calls.map((c) => (
                <tr key={c.request_id}>
                  <td>{formatDay(new Date(c.ts))}, {formatTimeUtc(c.ts)}<div className="sub mono">{c.request_id}</div></td>
                  <td><span className="mono">{c.api_id}</span></td>
                  <td>{keyName(c.key_id)}</td>
                  <td>{c.status < 400 ? <span className="badge ok">{c.status}</span> : <span className="badge bad">{c.status}</span>}</td>
                  <td className="r">{formatCredits(c.credits)}</td>
                  <td className="r">{c.latency_ms} ms</td>
                </tr>
              ))}
              {calls.calls.length === 0 && <tr><td colSpan={6} className="muted">No calls yet.</td></tr>}
            </tbody>
          </table>
        </div>
      </section>
    </>
  );
}
