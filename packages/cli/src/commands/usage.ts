// usage | usage calls | logs list | logs show. Reads from the usage Worker (console-api.md §5, ADR-031).
import type { App } from "../app";
import { type Parsed, command } from "../builder";
import { CliError, EXIT } from "../errors";
import { StreamTable } from "../stream";
import { enc, q } from "../http";
import { kv, table, time } from "../output";

type Usage = { days: { date: string; calls: number; failed: number; credits: string }[]; by_api: { api_id: string; calls: number; credits: string }[]; by_key: { key_id: string; calls: number; credits: string }[]; totals: { calls: number; failed: number; credits: string } };
type Call = { ts: string; request_id: string; api_id: string; key_id: string; status: number; credits: string; latency_ms: number };
type Log = Call & { method: string; path: string; mode: string; error_code: string | null; channel: string; api_version: number };
type Message = { headers?: Record<string, string>; body?: { text: string; bytes: number; truncated?: boolean; redacted?: boolean } };

const bar = (n: number, max: number, w = 24) => "█".repeat(max ? Math.round((n / max) * w) : 0) || (n ? "▏" : "");
const statusColor = (app: App, s: number) => (s < 400 ? app.c.ok(String(s)) : s < 500 ? app.c.warn(String(s)) : app.c.bad(String(s)));

export const summary = command<App>("usage", "1.0.0")
  .summary("Calls and credits per day, per API and per key.")
  .flag("days", "number", "Days to include.", { default: 7 })
  .flag("mode", "string", "Live or test calls.", { values: ["live", "test"], default: "live" })
  .handle(async (p, app) => {
    const u = await app.api.get<Usage>("read", `/v1/usage${q({ days: p.flags.days as number, mode: p.flags.mode as string })}`);
    const { c } = app;
    const max = Math.max(0, ...u.days.map((d) => d.calls));
    app.print(
      u,
      () =>
        [
          kv([["Calls", c.bold(String(u.totals.calls))], ["Failed", u.totals.failed ? c.warn(String(u.totals.failed)) : "0"], ["Credits", c.bold(u.totals.credits)]], c),
          "",
          table(u.days, [{ head: "Day", get: (d) => d.date }, { head: "Calls", get: (d) => String(d.calls), align: "right" }, { head: "", get: (d) => c.brand(bar(d.calls, max)) }, { head: "Credits", get: (d) => d.credits, align: "right" }], c),
          "",
          c.bold("By API"),
          table(u.by_api, [{ head: "API", get: (x) => x.api_id }, { head: "Calls", get: (x) => String(x.calls), align: "right" }, { head: "Credits", get: (x) => x.credits, align: "right" }], c),
        ].join("\n"),
      () => u.totals.credits,
    );
  });

export const calls = command<App>("usage.calls", "1.0.0")
  .summary("The latest calls.")
  .flag("limit", "number", "Most calls to show.", { default: 20 })
  .flag("mode", "string", "Live or test calls.", { values: ["live", "test"], default: "live" })
  .handle(async (p, app) => {
    const r = await app.api.get<{ calls: Call[] }>("read", `/v1/usage/calls${q({ limit: p.flags.limit as number, mode: p.flags.mode as string })}`);
    app.print(r, () => table(r.calls, [{ head: "Time", get: (x) => time(x.ts) }, { head: "API", get: (x) => x.api_id }, { head: "Status", get: (x) => statusColor(app, x.status) }, { head: "Credits", get: (x) => x.credits, align: "right" }, { head: "ms", get: (x) => String(x.latency_ms), align: "right" }, { head: "Request", get: (x) => app.c.muted(x.request_id) }], app.c));
  });

type LogPage = { rows: Log[]; next_cursor: string | null; total: number; retention_days: number };

const filters = (p: Parsed) => ({ q: p.flags.query as string, api: p.flags.api as string, status: p.flags.status as string });

/** Log rows printed one by one with fixed columns, or as NDJSON with --json. */
function logStream(app: App): (row: Log) => void {
  if (app.json) return (row) => app.out(JSON.stringify(row));
  if (app.quiet) return (row) => app.out(row.request_id);
  const { c } = app;
  const t = new StreamTable<Log>(
    [
      { head: "Time", width: 19, get: (x) => x.ts.replace("T", " ").slice(0, 19) },
      { head: "Request", width: 26, get: (x) => c.muted(x.request_id) },
      { head: "API", width: 26, get: (x) => x.api_id },
      { head: "Status", width: 30, get: (x) => statusColor(app, x.status) + (x.error_code ? c.muted(` ${x.error_code}`) : "") },
      { head: "Credits", width: 8, get: (x) => x.credits, align: "right" },
      { head: "ms", width: 6, get: (x) => String(x.latency_ms), align: "right" },
    ],
    c,
    app.out,
  );
  return (row) => t.row(row);
}

export const logs = command<App>("logs.list", "1.1.0")
  .summary("Search the audit log of requests.")
  .flag("query", "string", "Text to look for (request id, path, error code).")
  .flag("api", "string", "Only this API id (comma-separated for several).")
  .flag("status", "string", "Only these status classes or codes, like 4xx or 500.")
  .flag("limit", "number", "Most rows to show.", { default: 25 })
  .flag("cursor", "string", "Continue from a previous page.")
  .flag("all", "boolean", "Every matching row, page after page, printed as it arrives (NDJSON with --json).")
  .example("fnchain logs list --status 5xx")
  .example("fnchain logs list --all --json | jq -c 'select(.credits != \"0\")'")
  .handle(async (p, app) => {
    if (p.flags.all) {
      const emit = logStream(app);
      let cursor = p.flags.cursor as string | undefined;
      let shown = 0;
      do {
        const r = await app.api.get<LogPage>("read", `/v1/logs${q({ ...filters(p), limit: 100, cursor })}`);
        for (const row of r.rows) emit(row);
        shown += r.rows.length;
        cursor = r.next_cursor ?? undefined;
      } while (cursor);
      if (!app.json && !app.quiet) app.err(app.c.muted(shown ? `${shown} rows.` : "Nothing to show."));
      return;
    }
    const r = await app.api.get<LogPage>("read", `/v1/logs${q({ ...filters(p), limit: p.flags.limit as number, cursor: p.flags.cursor as string })}`);
    const { c } = app;
    app.print(
      r,
      () =>
        [
          table(r.rows, [{ head: "Time", get: (x) => time(x.ts) }, { head: "Request", get: (x) => c.muted(x.request_id) }, { head: "API", get: (x) => x.api_id }, { head: "Status", get: (x) => statusColor(app, x.status) + (x.error_code ? c.muted(` ${x.error_code}`) : "") }, { head: "Credits", get: (x) => x.credits, align: "right" }], c),
          c.muted(`${r.rows.length} of ${r.total}, kept ${r.retention_days} days.${r.next_cursor ? ` More: --cursor ${r.next_cursor} or --all` : ""}`),
        ].join("\n"),
      () => r.rows.map((x) => x.request_id).join("\n"),
    );
  });

export const tail = command<App>("logs.tail", "1.0.0")
  .summary("Follow requests as they happen, newest last, until Ctrl-C.")
  .flag("query", "string", "Text to look for (request id, path, error code).")
  .flag("api", "string", "Only this API id (comma-separated for several).")
  .flag("status", "string", "Only these status classes or codes, like 4xx or 500.")
  .flag("lines", "number", "Recent requests to show first.", { default: 10 })
  .flag("interval", "number", "Seconds between checks, at least 1.", { default: 2 })
  .example("fnchain logs tail --status 4xx,5xx")
  .example("fnchain logs tail --json | jq -c '{request_id, status}'")
  .handle(async (p, app) => {
    const every = Math.max(1, Number(p.flags.interval)) * 1000;
    const first = Math.min(100, Math.max(0, Math.floor(Number(p.flags.lines))));
    const emit = logStream(app);
    let stopped = false;
    const off = app.onInterrupt(async () => {
      stopped = true;
    });
    // `from` is inclusive, so rows at the newest timestamp are remembered and not printed twice.
    let since = app.now();
    let atSince = new Set<string>();
    const take = (rows: Log[]) => {
      for (const row of rows) {
        const ts = Date.parse(row.ts);
        if (ts < since || (ts === since && atSince.has(row.request_id))) continue;
        if (ts > since) {
          since = ts;
          atSince = new Set();
        }
        atSince.add(row.request_id);
        emit(row);
      }
    };
    try {
      if (first > 0) {
        const r = await app.api.get<LogPage>("read", `/v1/logs${q({ ...filters(p), limit: first })}`);
        const recent = [...r.rows].reverse();
        for (const row of recent) emit(row);
        const newest = recent.at(-1);
        if (newest) {
          since = Date.parse(newest.ts);
          atSince = new Set(recent.filter((row) => Date.parse(row.ts) === since).map((row) => row.request_id));
        }
      }
      if (!app.json && !app.quiet) app.err(app.c.muted("Following new requests. Ctrl-C stops."));
      let wait = every;
      while (!stopped) {
        await app.sleep(wait);
        if (stopped) break;
        try {
          let cursor: string | undefined;
          do {
            const r = await app.api.get<LogPage>("read", `/v1/logs${q({ ...filters(p), sort: "ts", dir: "asc", from: since, limit: 100, cursor })}`);
            take(r.rows);
            cursor = r.next_cursor ?? undefined;
          } while (cursor && !stopped);
          wait = every;
        } catch (e) {
          if (!(e instanceof CliError) || (e.exit !== EXIT.rateLimited && e.code !== "cli.network")) throw e;
          wait = Math.min(wait * 2, 30_000);
          if (!app.json && !app.quiet) app.err(app.c.muted(`${e.message} Checking again in ${Math.round(wait / 1000)} s.`));
        }
      }
    } finally {
      off();
    }
  });

export const show = command<App>("logs.show", "1.0.0")
  .summary("Show one request with its input and output, as kept in the audit log.")
  .arg("request-id", "Request id, like req_…")
  .handle(async (p, app) => {
    const d = await app.api.get<{ log: Log; request: Message | null; response: Message | null }>("read", `/v1/logs/${enc(p.args["request-id"] as string)}`);
    const { c } = app;
    const body = (m: Message | null) => (m?.body ? m.body.text + (m.body.truncated ? c.muted("\n… cut off") : "") : c.muted("not kept"));
    app.print(d, () =>
      [
        kv([["Request", d.log.request_id], ["Time", time(d.log.ts)], ["Call", `${d.log.method} ${d.log.path}`], ["API", `${d.log.api_id} v${d.log.api_version}`], ["Status", statusColor(app, d.log.status) + (d.log.error_code ? ` ${d.log.error_code}` : "")], ["Credits", d.log.credits], ["Latency", `${d.log.latency_ms} ms`], ["Key", d.log.key_id]], c),
        "",
        c.bold("Request"),
        body(d.request),
        "",
        c.bold("Response"),
        body(d.response),
      ].join("\n"),
    );
  });

export default [summary, calls, logs, tail, show];
