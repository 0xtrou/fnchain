import type { CSSProperties } from "react";
import { type StatusDay, dayTip, dayTone, formatDate, formatMs, formatPct } from "@/lib/status";

/**
 * One bar per day, oldest first, today last. A tap or hover shows the day: date, uptime and
 * incidents. Bars are focusable by pointer only (tabIndex -1): keyboard and screen reader users
 * get the same numbers from the strip's label and the figures next to it.
 */
export function StatusBars({ days, label, compact = false }: { days: StatusDay[]; label: string; compact?: boolean }) {
  const measured = days.filter((d) => d.pct !== null);
  const failed = measured.filter((d) => d.down > 0).length;
  const summary = measured.length === 0
    ? `${label}: no checks in the last ${days.length} days.`
    : `${label}: ${measured.length} of the last ${days.length} days have checks; ${failed === 0 ? "none had" : `${failed} had`} failed checks.`;
  return (
    <div className={compact ? "st-bars compact" : "st-bars"} role="img" aria-label={summary}>
      {days.map((d, i) => (
        <span key={d.date} className={`st-bar ${dayTone(d)}`} tabIndex={-1} style={{ "--i": i } as CSSProperties}>
          {!compact && (
            <span className="st-tip" aria-hidden="true">
              <b>{formatDate(d.date)}</b>
              {d.pct === null ? (
                <span>No data</span>
              ) : (
                <>
                  <span>
                    {formatPct(d.pct)} · {d.checks.toLocaleString("en-US")} checks
                  </span>
                  <span>
                    {d.incidents > 0
                      ? `${d.incidents} ${d.incidents === 1 ? "incident" : "incidents"}`
                      : d.down > 0
                        ? `${d.down} failed ${d.down === 1 ? "check" : "checks"}`
                        : "No incidents"}
                  </span>
                  {d.p50_ms !== null && (
                    <span className="faint">
                      p50 {formatMs(d.p50_ms)} · p95 {formatMs(d.p95_ms)}
                    </span>
                  )}
                </>
              )}
            </span>
          )}
          {compact && <span className="sr">{dayTip(d)}</span>}
        </span>
      ))}
    </div>
  );
}
