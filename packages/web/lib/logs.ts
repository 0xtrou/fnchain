// The logs table's state. It lives in the URL, so a view can be shared and the back button works.
import type { LogQuery, LogSort } from "./api/types";
import { formatDay } from "./pricing";

export type Dir = "asc" | "desc";
export type LogState = {
  q: string;
  api: string[];
  status: string[];
  key: string[];
  channel: string[];
  mode: string[];
  /** A preset id from RANGES, or null. */
  range: string | null;
  /** Custom range, `YYYY-MM-DD` in UTC. `to` is inclusive. */
  from: string | null;
  to: string | null;
  sort: LogSort;
  dir: Dir;
};

export const RANGES = [
  { id: "1h", label: "Last hour", ms: 3_600_000 },
  { id: "24h", label: "Last 24 hours", ms: 86_400_000 },
  { id: "7d", label: "Last 7 days", ms: 7 * 86_400_000 },
  { id: "30d", label: "Last 30 days", ms: 30 * 86_400_000 },
] as const;

export const SORTS: LogSort[] = ["ts", "latency_ms", "credits", "status", "api_id", "request_id", "method", "path", "key", "channel", "mode"];
export const DEFAULT_STATE: LogState = { q: "", api: [], status: [], key: [], channel: [], mode: [], range: null, from: null, to: null, sort: "ts", dir: "desc" };
export const CHANNELS = ["http", "mcp", "x402"];
export const MODES = ["live", "test"];

const LABELS: Record<string, string> = { live: "Live", test: "Test", http: "HTTP", mcp: "MCP", x402: "x402" };
/** Display name of a filter value. */
export const valueLabel = (v: string) => LABELS[v] ?? v;

type Params = Record<string, string | string[] | undefined>;

const first = (v: string | string[] | undefined) => (Array.isArray(v) ? v[0] : v);
const list = (v: string | string[] | undefined, ok: (s: string) => boolean): string[] => {
  const raw = (Array.isArray(v) ? v : [v]).flatMap((x) => (x ?? "").split(","));
  return [...new Set(raw.map((s) => s.trim()).filter((s) => s !== "" && ok(s)))].slice(0, 50);
};
const isDate = (s: string | undefined): s is string => !!s && /^\d{4}-\d{2}-\d{2}$/.test(s) && !Number.isNaN(Date.parse(`${s}T00:00:00Z`));

/** Read the URL's search params. Anything unknown is dropped, so a hand-edited URL cannot break the page. */
export function parseState(sp: Params): LogState {
  const sort = first(sp.sort) as LogSort | undefined;
  const range = first(sp.range);
  const from = first(sp.from);
  const to = first(sp.to);
  const preset = RANGES.some((r) => r.id === range) ? (range as string) : null;
  return {
    q: (first(sp.q) ?? "").slice(0, 200),
    api: list(sp.api, (s) => /^[a-z0-9._-]{1,80}$/.test(s)),
    status: list(sp.status, (s) => /^[1-5]xx$/.test(s) || /^[1-5]\d\d$/.test(s)),
    key: list(sp.key, (s) => /^[A-Za-z0-9_-]{1,80}$/.test(s)),
    channel: list(sp.channel, (s) => CHANNELS.includes(s)),
    mode: list(sp.mode, (s) => MODES.includes(s)),
    range: preset,
    from: preset ? null : isDate(from) ? from : null,
    to: preset ? null : isDate(to) ? to : null,
    sort: sort && SORTS.includes(sort) ? sort : "ts",
    dir: first(sp.dir) === "asc" ? "asc" : "desc",
  };
}

/** The URL search string for a state. Defaults are left out. */
export function toSearch(s: LogState): string {
  const p = new URLSearchParams();
  if (s.q) p.set("q", s.q);
  for (const k of ["api", "status", "key", "channel", "mode"] as const) if (s[k].length > 0) p.set(k, s[k].join(","));
  if (s.range) p.set("range", s.range);
  if (s.from) p.set("from", s.from);
  if (s.to) p.set("to", s.to);
  if (s.sort !== "ts" || s.dir !== "desc") {
    p.set("sort", s.sort);
    p.set("dir", s.dir);
  }
  return p.toString();
}

/** How many filters are set (the search text counts as one). */
export function activeFilters(s: LogState): number {
  return (s.q ? 1 : 0) + (["api", "status", "key", "channel", "mode"] as const).filter((k) => s[k].length > 0).length + (s.range || s.from || s.to ? 1 : 0);
}

/** The state as the read Worker takes it. Presets count back from `nowMs`. */
export function toQuery(s: LogState, nowMs: number, cursor?: string): LogQuery {
  const q: LogQuery = { sort: s.sort, dir: s.dir, limit: 50 };
  if (s.q) q.q = s.q;
  for (const k of ["api", "status", "key", "channel", "mode"] as const) if (s[k].length > 0) q[k] = s[k];
  const preset = RANGES.find((r) => r.id === s.range);
  if (preset) q.from = nowMs - preset.ms;
  if (s.from) q.from = Date.parse(`${s.from}T00:00:00Z`);
  if (s.to) q.to = Date.parse(`${s.to}T00:00:00Z`) + 86_400_000;
  if (cursor) q.cursor = cursor;
  return q;
}

/** "Live", "Live, Test" or "3 selected": what a facet button shows next to its name. */
export function summarize(values: string[], label: (v: string) => string = valueLabel): string {
  if (values.length === 0) return "";
  return values.length <= 2 ? values.map(label).join(", ") : `${values.length} selected`;
}

/** Text for the time range facet. */
export function rangeLabel(s: Pick<LogState, "range" | "from" | "to">): string {
  const preset = RANGES.find((r) => r.id === s.range);
  if (preset) return preset.label;
  const day = (d: string) => formatDay(new Date(`${d}T00:00:00Z`), true);
  if (s.from && s.to) return `${day(s.from)} to ${day(s.to)}`;
  if (s.from) return `From ${day(s.from)}`;
  if (s.to) return `Until ${day(s.to)}`;
  return "";
}

/** 5 Dec, 14:03:21 UTC. */
export function formatStamp(iso: string): string {
  const d = new Date(iso);
  const t = [d.getUTCHours(), d.getUTCMinutes(), d.getUTCSeconds()].map((n) => String(n).padStart(2, "0")).join(":");
  return `${formatDay(d)}, ${t} UTC`;
}

export const statusTone = (status: number): "ok" | "bad" | "warn" => (status < 400 ? "ok" : status < 500 ? "warn" : "bad");

/** Bytes as "412 B" or "41 KB". */
export function formatBytes(n: number): string {
  return n < 1024 ? `${n} B` : `${Math.round(n / 1024)} KB`;
}
