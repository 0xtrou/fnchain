import type { UsageDay } from "@/lib/api/types";
import { formatCredits } from "@/lib/credits";
import { formatDay, formatNumber } from "@/lib/pricing";

/** Daily credits as bars. The last bar is today. */
export function DayBars({ days, label = "Credits" }: { days: UsageDay[]; label?: string }) {
  const max = Math.max(1, ...days.map((d) => d.credits));
  const last = days[days.length - 1];
  const first = days[0];
  const peak = days.reduce((a, d) => (d.credits > a.credits ? d : a), days[0] ?? { date: "", credits: 0 });
  return (
    <div>
      <div className="bars" role="img" aria-label={`${label} per day over the last ${days.length} days. Peak ${formatCredits(peak.credits)} credits on ${peak.date}.`}>
        {days.map((d, i) => (
          <span
            key={d.date}
            className={i === days.length - 1 ? "bar today" : "bar"}
            style={{ height: `${Math.max(2, Math.round((d.credits / max) * 100))}%` }}
            title={`${formatDay(new Date(d.date))}: ${formatCredits(d.credits)} credits, ${formatNumber(d.calls)} calls`}
          />
        ))}
      </div>
      {first && last && (
        <div className="bars-axis fc">
          <span>{formatDay(new Date(first.date))}</span>
          <span>Today</span>
        </div>
      )}
    </div>
  );
}
