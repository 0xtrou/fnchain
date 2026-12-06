// search | describe | call | pricing | status. Discovery reads the public documents the website serves
// (search-index.json, openapi.json); `call` goes to the gateway with SNAPFZZ_API_KEY or the sign-in.
import { readFileSync } from "node:fs";
import type { App } from "../app";
import { command } from "../builder";
import { CliError, EXIT, usage } from "../errors";
import { kv, table, usd } from "../output";
import { badge } from "../tui/panel";

type SearchDoc = { id: string; section: string; title: string; href: string; summary: string; text: string };
type Version = { major: number; version: string; status: string; credit_tier: string; credits: string | null; input_schema: Schema; output_schema: Schema };
type Schema = { properties?: Record<string, { description?: string; type?: string | string[]; $ref?: string }>; required?: string[] };
type Op = { summary?: string; description?: string; "x-api-id"?: string; "x-credits"?: string | null; "x-credit-tier"?: string; "x-versions"?: Version[]; requestBody?: { content?: { "application/json"?: { examples?: Record<string, { value: unknown }> } } } };
type OpenApi = { paths: Record<string, Record<string, Op>> };

/** Rank API pages by how many query words they contain; the id and title count most. */
export function rank(docs: SearchDoc[], query: string, limit: number): SearchDoc[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const scored = docs
    .filter((d) => d.id.startsWith("api:"))
    .map((d) => {
      const head = `${d.title} ${d.id}`.toLowerCase();
      const body = `${d.summary} ${d.text} ${d.section}`.toLowerCase();
      const score = words.reduce((s, w) => s + (head.includes(w) ? 3 : 0) + (body.includes(w) ? 1 : 0), 0);
      const all = words.every((w) => head.includes(w) || body.includes(w));
      return { d, score: all ? score + 5 : score };
    })
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score || a.d.title.localeCompare(b.d.title));
  return scored.slice(0, limit).map((x) => x.d);
}

export function findOp(spec: OpenApi, id: string): { method: string; path: string; op: Op } | null {
  for (const [path, ops] of Object.entries(spec.paths)) {
    for (const [method, op] of Object.entries(ops)) {
      if (op["x-api-id"] === id || (op as { operationId?: string }).operationId === id) return { method: method.toUpperCase(), path, op };
    }
  }
  return null;
}

const openapi = (app: App) => app.api.get<OpenApi>("site", "/openapi.json", "none");

export const search = command<App>("search", "1.0.0")
  .summary("Find APIs by what they do.")
  .arg("query", "Words to look for, like 'swap quote' or 'decode tx'.", { variadic: true })
  .flag("limit", "number", "Most results to show.", { default: 10 })
  .example("snapfzz search decode transaction")
  .handle(async (p, app) => {
    const docs = await app.api.get<SearchDoc[]>("site", "/search-index.json", "none");
    const hits = rank(docs, (p.args.query as string[]).join(" "), Number(p.flags.limit));
    const rows = hits.map((d) => ({ id: d.id.slice(4), summary: d.summary, section: d.section, docs: new URL(d.href, app.origins.site).toString() }));
    app.print(
      { results: rows },
      () => table(rows, [{ head: "API", get: (r) => app.c.bold(r.id) }, { head: "What it does", get: (r) => r.summary }, { head: "Status", get: (r) => app.c.muted(r.section.split(" · ")[1] ?? "live") }], app.c),
      () => rows.map((r) => r.id).join("\n"),
    );
  });

export const describe = command<App>("describe", "1.0.0")
  .summary("Show an API's route, price, input fields and an example.")
  .arg("api", "API id, like evm.tx.decode.")
  .example("snapfzz describe evm.amm.quote")
  .handle(async (p, app) => {
    const id = p.args.api as string;
    const found = findOp(await openapi(app), id);
    if (!found) throw new CliError(`No API named ${id}.`, { exit: EXIT.invalidInput, code: "cli.unknown_api", fix: `Find one with snapfzz search.` });
    const { method, path, op } = found;
    const v = op["x-versions"]?.at(-1);
    const props = v?.input_schema.properties ?? {};
    const required = new Set(v?.input_schema.required ?? []);
    const examples = op.requestBody?.content?.["application/json"]?.examples ?? {};
    const first = Object.values(examples)[0]?.value;
    const data = { id, method, path, summary: op.summary, description: op.description, credits: op["x-credits"] ?? null, credit_tier: op["x-credit-tier"], versions: op["x-versions"]?.map((x) => ({ major: x.major, version: x.version, status: x.status })), input: props, required: [...required], example: first ?? null };
    const { c } = app;
    app.print(data, () => {
      const fields = Object.entries(props).map(([name, s]) => ({ name, req: required.has(name), type: Array.isArray(s.type) ? s.type.filter((t) => t !== "null").join("|") : (s.type ?? (s.$ref ? "enum" : "")), desc: s.description ?? "" }));
      return [
        `${c.bold(id)}  ${c.muted(`${method} ${path}`)}`,
        op.description ?? op.summary ?? "",
        "",
        kv([["Credits", op["x-credits"] ? `${op["x-credits"]} per call (${op["x-credit-tier"]})` : "quoted per job"], ["Versions", (op["x-versions"] ?? []).map((x) => `v${x.major} ${x.version} ${x.status}`).join(", ")]], c),
        "",
        c.bold("Input"),
        table(fields, [{ head: "Field", get: (f) => (f.req ? c.bold(f.name) : f.name) }, { head: "Type", get: (f) => c.muted(f.type) }, { head: "", get: (f) => (f.req ? c.warn("required") : "") }, { head: "Description", get: (f) => f.desc }], c),
        ...(first ? ["", c.bold("Example"), `snapfzz call ${id} --data '${JSON.stringify(first)}'`] : []),
      ].join("\n");
    });
  });

function readInput(p: { flags: Record<string, unknown> }): unknown {
  const file = p.flags.file === undefined ? undefined : String(p.flags.file);
  const raw = p.flags.data !== undefined ? String(p.flags.data) : file === "-" ? readFileSync(0, "utf8") : file ? readFileSync(file, "utf8") : null;
  if (raw === null) throw usage("Give the input with --data '<json>' or --file <path> (- for stdin).");
  try {
    return JSON.parse(raw);
  } catch {
    throw usage("The input is not valid JSON.");
  }
}

export const call = command<App>("call", "1.0.0")
  .summary("Call an API with JSON input and print its output.")
  .arg("api", "API id, like evm.tx.decode.")
  .flag("data", "string", "Input as JSON.", { short: "d" })
  .flag("file", "string", "Read the input from a JSON file, or - for stdin.", { short: "f" })
  .flag("api-version", "string", "Major version to call (Snapfzz-Version header).")
  .example(`snapfzz call evm.amm.quote --data '{"model":"constant_product","amount_in":"1000","reserve_in":"10000","reserve_out":"10000"}'`)
  .handle(async (p, app) => {
    const id = p.args.api as string;
    const input = readInput(p);
    const found = findOp(await openapi(app), id);
    if (!found) throw new CliError(`No API named ${id}.`, { exit: EXIT.invalidInput, code: "cli.unknown_api", fix: "Find one with snapfzz search." });
    const headers: Record<string, string> = p.flags["api-version"] ? { "Snapfzz-Version": String(p.flags["api-version"]) } : {};
    const r = await app.api.call<unknown>("api", found.path, { method: found.method, body: input, auth: "key", headers, timeoutMs: 120_000 });
    const meta = { request_id: r.headers.get("X-Request-Id"), credits_used: r.headers.get("X-Credits-Used"), credits_remaining: r.headers.get("X-Credits-Remaining"), api_version: r.headers.get("X-Api-Version") };
    if (!app.quiet && !app.json) app.err(app.c.muted(`${meta.request_id ?? ""} · ${meta.credits_used ?? "0"} credits${meta.credits_remaining ? ` · ${meta.credits_remaining} left` : ""}`));
    app.out(JSON.stringify(app.json ? { output: r.data, meta } : r.data, null, 2));
  });

type Pricing = { plans: { id: string; name: string; credits_month: string; rate_limit_rps: number; benefit_slots: number; gacha_pulls_month: number; price: { month_usd_cents: number; year_per_month_usd_cents: number } }[]; topup: { usd_cents_per_thousand_credits: number; min_credits: string; max_credits: string; step_credits: string } };

export const pricing = command<App>("pricing", "1.0.0")
  .summary("Show plans, prices and top-up rates.")
  .handle(async (_p, app) => {
    const d = await app.api.get<Pricing>("billing", "/v1/pricing", "none");
    const { c } = app;
    app.print(d, () =>
      [
        table(d.plans, [{ head: "Plan", get: (x) => c.bold(x.name) }, { head: "Month", get: (x) => usd(x.price.month_usd_cents), align: "right" }, { head: "Yearly, per month", get: (x) => usd(x.price.year_per_month_usd_cents), align: "right" }, { head: "Credits a month", get: (x) => x.credits_month, align: "right" }, { head: "Req/s", get: (x) => String(x.rate_limit_rps), align: "right" }, { head: "Perks", get: (x) => String(x.benefit_slots), align: "right" }, { head: "Draws", get: (x) => String(x.gacha_pulls_month), align: "right" }], c),
        "",
        c.muted(`Top-ups: ${usd(d.topup.usd_cents_per_thousand_credits)} per 1,000 credits, ${d.topup.min_credits} to ${d.topup.max_credits} in steps of ${d.topup.step_credits}. One credit is $0.01 of API calls.`),
      ].join("\n"),
    );
  });

type Status = { status: string; generated_at: string; components: { id: string; name: string; status: string; last_ms: number | null; uptime: { "24h": { pct: number | null } } }[] };

export const status = command<App>("status", "1.0.0")
  .summary("Show whether Snapfzz services are up.")
  .handle(async (_p, app) => {
    const d = await app.api.get<Status>("status", "/v1/status", "none");
    const { c } = app;
    const tone = (s: string) => (s === "operational" ? "ok" : s === "degraded" ? "warn" : "bad");
    app.print(
      d,
      () => [`${badge(c, tone(d.status), c.bold(d.status === "operational" ? "All systems operational" : d.status))}`, "", table(d.components, [{ head: "Service", get: (x) => x.name }, { head: "Status", get: (x) => badge(c, tone(x.status), x.status) }, { head: "Latency", get: (x) => (x.last_ms === null ? "" : `${x.last_ms} ms`), align: "right" }, { head: "24h uptime", get: (x) => (x.uptime["24h"].pct === null ? "" : `${x.uptime["24h"].pct.toFixed(2)}%`), align: "right" }], c)].join("\n"),
      () => d.status,
    );
  });

export default [search, describe, call, pricing, status];
