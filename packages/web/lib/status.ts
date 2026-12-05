// Types of GET /v1/status (snapfzz-status-probe, ADR-030) and the pure helpers the status page
// and the landing strip use. Every number shown comes from the probe's checks; a day or window
// without checks is shown as "No data", never as 100%.

export type StatusLevel = "operational" | "degraded" | "down" | "unknown";

export type UptimeWindow = { checks: number; ok: number; pct: number | null };
export type UptimeWindows = { "24h": UptimeWindow; "7d": UptimeWindow; "30d": UptimeWindow; "90d": UptimeWindow };

export type StatusDay = {
  date: string;
  checks: number;
  ok: number;
  slow: number;
  down: number;
  pct: number | null;
  incidents: number;
  p50_ms: number | null;
  p95_ms: number | null;
};

export type StatusComponent = {
  id: string;
  name: string;
  status: StatusLevel;
  last_checked: string | null;
  last_code: number | null;
  last_ms: number | null;
  uptime: UptimeWindows;
  latency_24h: { p50_ms: number | null; p95_ms: number | null; samples: number };
  days: StatusDay[];
};

export type StatusIncident = { id: number; component: string; name: string; started: string; ended: string | null; minutes: number };

export type StatusView = {
  generated_at: string;
  monitoring_since: string | null;
  interval_s: number;
  status: StatusLevel;
  overall: { uptime: UptimeWindows; days: StatusDay[] };
  components: StatusComponent[];
  incidents: StatusIncident[];
  /** Set only by the dev mock (SNAPFZZ_MOCK=1). Never set by the Worker. */
  mock?: true;
};

const HEADLINE: Record<StatusLevel, string> = {
  operational: "All systems operational",
  degraded: "Some systems are degraded",
  down: "Outage",
  unknown: "No recent checks",
};

const LABEL: Record<StatusLevel, string> = {
  operational: "Operational",
  degraded: "Degraded",
  down: "Down",
  unknown: "No data",
};

export const statusLabel = (s: StatusLevel) => LABEL[s];

/** The banner line: the overall state, and for an outage the parts that are down. */
export function headline(v: StatusView): string {
  if (v.status !== "down") return HEADLINE[v.status];
  const names = v.components.filter((c) => c.status === "down").map((c) => c.name);
  return names.length > 0 ? `${HEADLINE.down}: ${names.join(", ")}` : HEADLINE.down;
}

/** `99.98%`. Rounded down by the Worker to 3 decimals; shown with 2, never rounded up to 100. */
export function formatPct(pct: number | null): string {
  if (pct === null) return "No data";
  const shown = Math.floor(pct * 100) / 100;
  return `${shown.toFixed(2)}%`;
}

export function formatMs(ms: number | null): string {
  if (ms === null) return "–";
  return ms >= 1000 ? `${(ms / 1000).toFixed(ms >= 10_000 ? 0 : 1)} s` : `${ms} ms`;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** `2026-12-05` → `5 Dec 2026` (UTC, as the Worker counts days). */
export function formatDate(iso: string, withYear = true): string {
  const d = new Date(iso.length === 10 ? `${iso}T00:00:00Z` : iso);
  if (Number.isNaN(d.getTime())) return iso;
  const base = `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]}`;
  return withYear ? `${base} ${d.getUTCFullYear()}` : base;
}

/** `5 Dec 2026, 14:03 UTC`. */
export function formatTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const hh = String(d.getUTCHours()).padStart(2, "0");
  const mm = String(d.getUTCMinutes()).padStart(2, "0");
  return `${formatDate(iso)}, ${hh}:${mm} UTC`;
}

export function formatDuration(minutes: number): string {
  if (minutes < 1) return "under a minute";
  if (minutes < 60) return `${minutes} min`;
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}

export type BarTone = "none" | "ok" | "warn" | "bad";

/** A day's colour: grey without checks, ok without failures, warn for single failed checks,
 *  bad for a day with an incident or under 99% of checks passing. */
export function dayTone(d: StatusDay): BarTone {
  if (d.pct === null || d.checks === 0) return "none";
  if (d.incidents > 0 || d.pct < 99) return "bad";
  if (d.down > 0) return "warn";
  return "ok";
}

/** The tooltip text of one day. */
export function dayTip(d: StatusDay): string {
  if (d.pct === null) return `${formatDate(d.date)}: no data`;
  const parts = [`${formatDate(d.date)}: ${formatPct(d.pct)} of ${d.checks.toLocaleString("en-US")} checks passed`];
  if (d.incidents > 0) parts.push(`${d.incidents} ${d.incidents === 1 ? "incident" : "incidents"}`);
  else if (d.down > 0) parts.push(`${d.down} failed ${d.down === 1 ? "check" : "checks"}`);
  return parts.join(", ");
}
