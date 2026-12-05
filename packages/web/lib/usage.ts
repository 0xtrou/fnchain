import type { UsageDay } from "./api/types";

export type Totals = { calls: number; failed: number; credits: number };

export function sumDays(days: UsageDay[]): Totals {
  return days.reduce((a, d) => ({ calls: a.calls + d.calls, failed: a.failed + d.failed, credits: a.credits + d.credits }), { calls: 0, failed: 0, credits: 0 });
}

/** Splits an oldest-first series into the last `n` days and the `n` days before them. */
export function splitPeriods(days: UsageDay[], n: number): { current: UsageDay[]; previous: UsageDay[] } {
  const sorted = [...days].sort((a, b) => a.date.localeCompare(b.date));
  return { current: sorted.slice(-n), previous: sorted.slice(-2 * n, -n) };
}

/** Whole-number percent change, or null when there is nothing to compare with. */
export function pctChange(now: number, before: number): number | null {
  if (before <= 0) return null;
  return Math.round(((now - before) / before) * 100);
}

export function failRate(t: Totals): string {
  if (t.calls === 0) return "0%";
  const pct = (t.failed / t.calls) * 100;
  return `${pct < 10 ? pct.toFixed(1) : Math.round(pct)}%`;
}
