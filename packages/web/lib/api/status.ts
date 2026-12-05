// The status view from snapfzz-status-probe (ADR-030), fetched on the server and cached 60 s.
// SNAPFZZ_MOCK=1 returns generated data marked `mock: true`, which the page labels as mock.
// Production never mocks: if the Worker cannot be reached, the page says so and shows no numbers.
import { env, isMock } from "../env";
import type { StatusComponent, StatusDay, StatusIncident, StatusLevel, StatusView, UptimeWindow, UptimeWindows } from "../status";

export const STATUS_REVALIDATE_S = 60;

export function statusOrigin(): string {
  return (env("SNAPFZZ_STATUS_ORIGIN") ?? "http://127.0.0.1:8794").replace(/\/$/, "");
}

export async function getStatus(): Promise<StatusView | null> {
  if (isMock()) return mockStatus(new Date());
  try {
    const res = await fetch(`${statusOrigin()}/v1/status`, {
      headers: { Accept: "application/json" },
      next: { revalidate: STATUS_REVALIDATE_S },
      signal: AbortSignal.timeout(5000),
    });
    if (!res.ok) return null;
    const v = (await res.json()) as StatusView;
    return Array.isArray(v.components) && Array.isArray(v.overall?.days) ? v : null;
  } catch {
    return null;
  }
}

const DAY_MS = 86_400_000;
const NAMES: [string, string][] = [
  ["website", "Website"],
  ["console", "Console"],
  ["api", "API"],
  ["mcp", "MCP server"],
  ["signin", "Sign-in"],
  ["billing", "Billing"],
  ["usage", "Usage"],
];

/** A small deterministic generator, so the mock looks the same on every render. */
function rand(seed: number): number {
  const x = Math.sin(seed * 12.9898) * 43758.5453;
  return x - Math.floor(x);
}

function window(days: StatusDay[], n: number): UptimeWindow {
  const last = days.slice(-n);
  const checks = last.reduce((a, d) => a + d.checks, 0);
  const ok = last.reduce((a, d) => a + d.ok, 0);
  return { checks, ok, pct: checks === 0 ? null : Math.floor((ok * 100_000) / checks) / 1000 };
}

function windows(days: StatusDay[]): UptimeWindows {
  return { "24h": window(days, 1), "7d": window(days, 7), "30d": window(days, 30), "90d": window(days, 90) };
}

/** Dev only: 90 days where monitoring started 41 days ago, with a few failures and one incident. */
export function mockStatus(now: Date): StatusView {
  const today = Math.floor(now.getTime() / DAY_MS) * DAY_MS;
  const since = today - 40 * DAY_MS + 9 * 3_600_000;
  const minutesToday = Math.floor((now.getTime() - today) / 60_000);
  const incidents: StatusIncident[] = [
    { id: 2, component: "billing", name: "Billing", started: new Date(today - 6 * DAY_MS + 51_480_000).toISOString(), ended: new Date(today - 6 * DAY_MS + 52_140_000).toISOString(), minutes: 11 },
    { id: 1, component: "api", name: "API", started: new Date(today - 23 * DAY_MS + 7_200_000).toISOString(), ended: new Date(today - 23 * DAY_MS + 7_440_000).toISOString(), minutes: 4 },
  ];
  const components: StatusComponent[] = NAMES.map(([id, name], ci) => {
    const days: StatusDay[] = Array.from({ length: 90 }, (_, i) => {
      const start = today - (89 - i) * DAY_MS;
      const date = new Date(start).toISOString().slice(0, 10);
      const checks = start + DAY_MS <= since ? 0 : start < since ? Math.floor((start + DAY_MS - since) / 60_000) : start === today ? minutesToday : 1440;
      const incident = incidents.filter((x) => x.component === id && x.started.slice(0, 10) === date);
      const down = checks === 0 ? 0 : incident.reduce((a, x) => a + x.minutes, 0) + (rand(ci * 97 + i) > 0.9 ? 1 : 0);
      const slow = checks === 0 ? 0 : Math.floor(rand(ci * 31 + i) * 3);
      const base = id === "website" || id === "console" ? 180 : 40;
      return {
        date,
        checks,
        ok: checks - down,
        slow,
        down,
        pct: checks === 0 ? null : Math.floor(((checks - down) * 100_000) / checks) / 1000,
        incidents: incident.length,
        p50_ms: checks === 0 ? null : base + Math.floor(rand(ci + i) * 20),
        p95_ms: checks === 0 ? null : base * 3 + Math.floor(rand(ci * 7 + i) * 80),
      };
    });
    const status: StatusLevel = id === "usage" ? "degraded" : "operational";
    const p50 = id === "website" || id === "console" ? 190 : 50;
    return {
      id,
      name,
      status,
      last_checked: new Date(Math.floor(now.getTime() / 60_000) * 60_000).toISOString(),
      last_code: 200,
      last_ms: id === "usage" ? 1_650 : p50,
      uptime: windows(days),
      latency_24h: { p50_ms: p50, p95_ms: p50 * 3, samples: minutesToday },
      days,
    };
  });
  const overallDays: StatusDay[] = (components[0]?.days ?? []).map((d, i) => {
    const all = components.flatMap((c) => c.days.slice(i, i + 1));
    const checks = all.reduce((a, x) => a + x.checks, 0);
    const ok = all.reduce((a, x) => a + x.ok, 0);
    return {
      date: d.date,
      checks,
      ok,
      slow: all.reduce((a, x) => a + x.slow, 0),
      down: all.reduce((a, x) => a + x.down, 0),
      pct: checks === 0 ? null : Math.floor((ok * 100_000) / checks) / 1000,
      incidents: all.reduce((a, x) => a + x.incidents, 0),
      p50_ms: null,
      p95_ms: null,
    };
  });
  return {
    generated_at: now.toISOString(),
    monitoring_since: new Date(since).toISOString(),
    interval_s: 60,
    status: "degraded",
    overall: { uptime: windows(overallDays), days: overallDays },
    components,
    incidents,
    mock: true,
  };
}
