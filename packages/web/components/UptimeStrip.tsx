import Link from "next/link";
import type { CSSProperties } from "react";
import { getStatus } from "@/lib/api/status";
import { dayTip, dayTone, formatPct, headline } from "@/lib/status";

/**
 * Landing page strip: uptime of all components over the last 30 days, one bar per day, and a link
 * to /status. Numbers come from the status Worker; without them the strip shows only the link.
 */
export async function UptimeStrip() {
  const v = await getStatus();
  const days = v?.overall.days.slice(-30) ?? [];
  const pct = v?.overall.uptime["30d"].pct ?? null;
  return (
    <Link href="/status" className="card st-strip" aria-label={v ? `Status: ${headline(v)}. Uptime ${formatPct(pct)} over 30 days.` : "Status"}>
      <span className="st-strip-head">
        <span className={`st-dot ${v?.status ?? "unknown"}`} aria-hidden="true" />
        <span className="st-strip-title">{v ? headline(v) : "System status"}</span>
        {v?.mock && <span className="st-mock-tag">Mock data</span>}
      </span>
      {v && (
        <span className="st-strip-body">
          <span className="st-strip-pct num">
            {formatPct(pct)}
            <span className="muted"> uptime, last 30 days</span>
          </span>
          <span className="st-bars compact" aria-hidden="true">
            {days.map((d, i) => (
              <span key={d.date} className={`st-bar ${dayTone(d)}`} style={{ "--i": i } as CSSProperties} title={dayTip(d)} />
            ))}
          </span>
        </span>
      )}
      <span className="st-strip-link">View status →</span>
    </Link>
  );
}
