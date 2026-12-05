import type { Metadata } from "next";
import { StatusBars } from "@/components/StatusBars";
import { getStatus } from "@/lib/api/status";
import {
  type StatusComponent,
  type StatusLevel,
  type StatusView,
  type UptimeWindow,
  formatDate,
  formatDuration,
  formatMs,
  formatPct,
  formatTime,
  headline,
  statusLabel,
} from "@/lib/status";

export const metadata: Metadata = {
  title: "Status",
  description: "Uptime of the Snapfzz website, console, API, MCP server, sign-in, billing and usage, checked every minute.",
};

const BADGE: Record<StatusLevel, string> = { operational: "badge ok", degraded: "badge warn", down: "badge bad", unknown: "badge" };
const WINDOWS = [
  ["24h", "Last 24 hours"],
  ["7d", "Last 7 days"],
  ["30d", "Last 30 days"],
  ["90d", "Last 90 days"],
] as const;

function lastCheck(v: StatusView): string | null {
  const times = v.components.map((c) => c.last_checked).filter((t): t is string => t !== null).sort();
  return times.at(-1) ?? null;
}

function Fig({ label, w }: { label: string; w: UptimeWindow }) {
  return (
    <div className="st-fig">
      <span className="st-fl">{label}</span>
      <span className="st-fv num">{formatPct(w.pct)}</span>
      <span className="st-fc num">{w.checks === 0 ? "No checks" : `${w.ok.toLocaleString("en-US")} of ${w.checks.toLocaleString("en-US")} checks up`}</span>
    </div>
  );
}

function ComponentRow({ c }: { c: StatusComponent }) {
  return (
    <li className="st-comp">
      <div className="st-comp-top">
        <div className="st-comp-name">
          <b>{c.name}</b>
          <span className={BADGE[c.status]}>{statusLabel(c.status)}</span>
        </div>
        <div className="st-comp-nums num">
          <span title="Median and 95th percentile response time, last 24 hours">
            <span className="faint">p50</span> {formatMs(c.latency_24h.p50_ms)} <span className="faint">p95</span> {formatMs(c.latency_24h.p95_ms)}
          </span>
          <span>
            {formatPct(c.uptime["90d"].pct)} <span className="faint">90 days</span>
          </span>
        </div>
      </div>
      <StatusBars days={c.days} label={`${c.name}, uptime per day`} />
      <div className="st-axis faint">
        <span>
          <span className="m-hide">90 days ago</span>
          <span className="m-only">30 days ago</span>
        </span>
        <span className="st-axis-mid">
          {formatPct(c.uptime["30d"].pct)} last 30 days · {formatPct(c.uptime["24h"].pct)} last 24 hours
        </span>
        <span>Today</span>
      </div>
    </li>
  );
}

export default async function StatusPage() {
  const v = await getStatus();
  const checked = v ? lastCheck(v) : null;
  return (
    <div className="wrap st-page">
      <header className="st-head">
        <h1 className="h1 st-title">Status</h1>
        <p className="lead">Each part of Snapfzz is checked once a minute at its public address. Every number on this page comes from those checks.</p>
      </header>

      {v === null ? (
        <section className="card st-banner unknown" role="status">
          <span className="st-dot unknown" aria-hidden="true" />
          <div className="stack">
            <b className="st-banner-title">Status data is unavailable</b>
            <span className="muted">The status service did not answer. Try again in a minute.</span>
          </div>
        </section>
      ) : (
        <>
          {v.mock && (
            <p className="notice st-mock" role="note">
              <b>Mock data.</b> SNAPFZZ_MOCK=1 is set, so these numbers are generated for development. They are not measured.
            </p>
          )}
          <section className={`card st-banner ${v.status}`} role="status">
            <span className={`st-dot ${v.status}`} aria-hidden="true" />
            <div className="stack">
              <b className="st-banner-title">{headline(v)}</b>
              <span className="muted">
                {checked ? `Last check ${formatTime(checked)}` : "No checks yet"}
                {v.monitoring_since && ` · Monitoring since ${formatDate(v.monitoring_since)}`}
              </span>
            </div>
          </section>

          <section className="card st-figs" aria-label="Uptime of all components">
            {WINDOWS.map(([k, label]) => <Fig key={k} label={label} w={v.overall.uptime[k]} />)}
          </section>

          <section className="card st-list" aria-labelledby="st-components">
            <div className="st-list-head">
              <h2 id="st-components">Components</h2>
              <span className="st-legend faint">
                <span className="st-key ok" /> No failures <span className="st-key warn" /> Failed checks <span className="st-key bad" /> Incident <span className="st-key none" /> No data
              </span>
            </div>
            <ul className="st-comps">
              {v.components.map((c) => <ComponentRow key={c.id} c={c} />)}
            </ul>
          </section>

          <section className="st-section" aria-labelledby="st-incidents">
            <h2 id="st-incidents" className="h3">Incidents</h2>
            {v.incidents.length === 0 ? (
              <p className="muted">{v.monitoring_since ? `No incidents since monitoring started on ${formatDate(v.monitoring_since)}.` : "No incidents."}</p>
            ) : (
              <ul className="card st-incidents">
                {v.incidents.map((i) => (
                  <li key={i.id} className="st-incident">
                    <span className={`st-dot ${i.ended ? "ended" : "down"}`} aria-hidden="true" />
                    <div className="stack">
                      <b>
                        {i.name} {i.ended ? "was down" : "is down"}
                      </b>
                      <span className="muted num">
                        {formatTime(i.started)}
                        {i.ended ? ` to ${formatTime(i.ended)} · ${formatDuration(i.minutes)}` : ` · ongoing for ${formatDuration(i.minutes)}`}
                      </span>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="st-section" aria-labelledby="st-method">
            <h2 id="st-method" className="h3">How it is measured</h2>
            <ul className="st-method muted">
              <li>A check is one GET request to the public address, sent from Cloudflare&apos;s network every {v.interval_s} seconds.</li>
              <li>Up: a 2xx answer. An answer slower than 1.5 s (3 s for web pages) still counts as up, and marks the component as degraded.</li>
              <li>Down: any other status, a redirect, or no answer within 10 s. Two down checks in a row start an incident; the first good check ends it.</li>
              <li>Uptime is the share of checks that were up. Minutes without a check are not counted, and days without checks are grey.</li>
              <li>Days are UTC. Response time is measured to the response headers and shown to the nearest 10 ms.</li>
            </ul>
          </section>
        </>
      )}
    </div>
  );
}
