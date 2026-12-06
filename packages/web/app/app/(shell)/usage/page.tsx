import type { Metadata } from "next";
import Link from "next/link";
import { DayBars } from "@/components/DayBars";
import { withSession } from "@/lib/api";
import { apiById } from "@/lib/config";
import { formatCredits } from "@/lib/credits";
import { formatNumber } from "@/lib/pricing";
import { ByApiTable, ByDayTable, ByKeyTable, CallsTable, type CallRow, type DayRow, type SpendRow } from "@/components/tables/UsageTables";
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
  const apiRows: SpendRow[] = byApi.map((a) => ({ id: a.api_id, label: a.api_id, calls: a.calls, credits: a.credits, share: a.credits / maxApi, docs: apiById(a.api_id) !== undefined }));
  const keyRows: SpendRow[] = byKey.map((k) => ({ id: k.key_id, label: keyName(k.key_id), calls: k.calls, credits: k.credits, share: k.credits / maxKey, docs: false }));
  const dayRows: DayRow[] = [...usage.days].reverse().map((d) => ({ date: d.date, calls: d.calls, failed: d.failed, credits: d.credits }));
  const callRows: CallRow[] = calls.calls.map((c) => ({
    request_id: c.request_id, ts: c.ts, api_id: c.api_id, key: keyName(c.key_id), status: c.status,
    result: c.status < 400 ? "OK" : "Error", credits: c.credits, latency_ms: c.latency_ms,
  }));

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
          <ByApiTable rows={apiRows} />
        </section>
        <section className="card" style={{ minWidth: 0 }}>
          <div className="tbl-head"><div><h2>By key</h2><p>Credits used by each key</p></div></div>
          <ByKeyTable rows={keyRows} />
        </section>
      </div>

      <section className="card">
        <div className="tbl-head"><div><h2>By day</h2><p>Last {days} days</p></div></div>
        <ByDayTable rows={dayRows} />
      </section>

      <section className="card" id="calls">
        <div className="tbl-head"><div><h2>Recent calls</h2><p>Last {calls.calls.length} calls</p></div></div>
        <CallsTable rows={callRows} />
      </section>
    </>
  );
}
