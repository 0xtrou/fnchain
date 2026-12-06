// usage | usage calls | logs list | logs show. Reads from the usage Worker (console-api.md §5, ADR-031).
import type { App } from "../app";
import { command } from "../builder";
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

export const logs = command<App>("logs.list", "1.0.0")
  .summary("Search the audit log of requests.")
  .flag("query", "string", "Text to look for (request id, path, error code).")
  .flag("api", "string", "Only this API id (comma-separated for several).")
  .flag("status", "string", "Only these status classes or codes, like 4xx or 500.")
  .flag("limit", "number", "Most rows to show.", { default: 25 })
  .flag("cursor", "string", "Continue from a previous page.")
  .handle(async (p, app) => {
    const r = await app.api.get<{ rows: Log[]; next_cursor: string | null; total: number; retention_days: number }>("read", `/v1/logs${q({ q: p.flags.query as string, api: p.flags.api as string, status: p.flags.status as string, limit: p.flags.limit as number, cursor: p.flags.cursor as string })}`);
    const { c } = app;
    app.print(
      r,
      () =>
        [
          table(r.rows, [{ head: "Time", get: (x) => time(x.ts) }, { head: "Request", get: (x) => c.muted(x.request_id) }, { head: "API", get: (x) => x.api_id }, { head: "Status", get: (x) => statusColor(app, x.status) + (x.error_code ? c.muted(` ${x.error_code}`) : "") }, { head: "Credits", get: (x) => x.credits, align: "right" }], c),
          c.muted(`${r.rows.length} of ${r.total}, kept ${r.retention_days} days.${r.next_cursor ? ` More: --cursor ${r.next_cursor}` : ""}`),
        ].join("\n"),
      () => r.rows.map((x) => x.request_id).join("\n"),
    );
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

export default [summary, calls, logs, show];
