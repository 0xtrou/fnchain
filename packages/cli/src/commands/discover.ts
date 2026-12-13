// search | describe | call | pricing | status. `search` asks `GET /v1/search` (the same full-text search
// as MCP); `describe` reads the public openapi.json; `call` goes to the gateway with FNCHAIN_API_KEY or the sign-in; `status` prints the public status page.
import { readFileSync } from "node:fs";
import type { App } from "../app";
import { command } from "../builder";
import { CliError, EXIT, fromApi, usage } from "../errors";
import { q } from "../http";
import { batch } from "./batch";
import { kv, table, usd } from "../output";
import { statusPage } from "../config";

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

const stale = (app: App) => (ms: number) => app.err(app.c.muted(`Offline: using the API list from ${Math.round(ms / 60_000)} min ago.`));
const openapi = (app: App) => app.api.doc<OpenApi>("site", "/openapi.json", stale(app));

/** One hit of `GET /v1/search` (the search MCP uses too). */
export type SearchHit = { id: string; kind: "api" | "local"; chain: string; status: string; summary: string; docs: string; score: number; matched: string[]; endpoint?: string; command?: string; credits?: string };
export type SearchReply = { query: string; total: number; offset: number; limit: number; next_offset: number | null; note?: string; suggestions?: string[]; hint?: string; results: SearchHit[] };

/** The search on the website's index, for an API server that does not have `GET /v1/search` yet. */
async function searchOffline(app: App, query: string, offset: number, limit: number): Promise<SearchReply> {
  const docs = await app.api.doc<SearchDoc[]>("site", "/search-index.json", stale(app));
  const all = rank(docs, query, Number.MAX_SAFE_INTEGER).filter((d) => !d.section.endsWith("coming soon"));
  const page = all.slice(offset, offset + limit);
  const end = offset + page.length;
  return {
    query,
    total: all.length,
    offset,
    limit,
    next_offset: end < all.length ? end : null,
    results: page.map((d) => ({ id: d.id.slice(4), kind: "api", chain: "", status: "live", summary: d.summary, docs: new URL(d.href, app.origins.site).toString(), score: 0, matched: [] })),
  };
}

export const search = command<App>("search", "1.1.0")
  .summary("Find live APIs and free local tools by what they do. Full-text: ids, names, descriptions, input fields and chain names; plurals and typos are fine.")
  .arg("query", "Words to look for, like 'swap quote' or 'decode tx'. Leave out or * to list everything.", { variadic: true, required: false })
  .flag("limit", "number", "Most results to show, 1 to 100.", { default: 20 })
  .flag("offset", "number", "Skip this many results (the next_offset of the previous page).", { default: 0 })
  .flag("chain", "string", "Keep one chain: evm, solana, ton, sui, bitcoin or multi (ethereum, btc work too).")
  .example("fnchain search decode transaction")
  .example("fnchain search liquidation price --json")
  .example("fnchain search --chain evm --limit 100")
  .handle(async (p, app) => {
    const query = ((p.args.query as string[] | undefined) ?? []).join(" ");
    const limit = Math.min(100, Math.max(1, Number(p.flags.limit)));
    const offset = Math.max(0, Number(p.flags.offset));
    const path = `/v1/search${q({ q: query, chain: p.flags.chain as string | undefined, offset, limit })}`;
    let r: SearchReply;
    try {
      r = await app.api.get<SearchReply>("api", path, "none");
    } catch (e) {
      if (!(e instanceof CliError) || e.code !== "route_not_found" || p.flags.chain) throw e;
      r = await searchOffline(app, query, offset, limit);
    }
    const { c } = app;
    app.print(
      r,
      () => {
        if (r.results.length === 0) return [c.muted(r.hint ?? "Nothing matches."), ...(r.suggestions?.length ? [`Try: ${r.suggestions.join(", ")}`] : [])].join("\n");
        const rows = table(
          r.results,
          [
            { head: "API", get: (h) => c.bold(h.id) },
            { head: "What it does", get: (h) => h.summary },
            { head: "Use", get: (h) => c.muted(h.command ?? h.endpoint ?? "") },
          ],
          c,
        );
        const more = r.next_offset !== null ? c.muted(`${r.offset + 1} to ${r.offset + r.results.length} of ${r.total}. More: --offset ${r.next_offset}`) : c.muted(`${r.total} found.`);
        return `${rows}\n${more}`;
      },
      () => r.results.map((h) => h.id).join("\n"),
    );
  });

/** Look up a free local CLI tool by exact id when it is not an HTTP OpenAPI operation. */
async function findLocal(app: App, id: string): Promise<SearchHit | null> {
  try {
    const r = await app.api.get<SearchReply>("api", `/v1/search${q({ q: id, limit: 20 })}`, "none");
    return r.results.find((h) => h.id === id && h.kind === "local") ?? null;
  } catch {
    return null;
  }
}

export const describe = command<App>("describe", "1.0.0")
  .summary("Show an API's route, price, input fields and an example.")
  .arg("api", "API id, like evm.tx.decode.")
  .example("fnchain describe evm.amm.quote")
  .handle(async (p, app) => {
    const id = p.args.api as string;
    const found = findOp(await openapi(app), id);
    if (!found) {
      const local = await findLocal(app, id);
      if (local) {
        const data = {
          id: local.id,
          kind: "local" as const,
          chain: local.chain,
          status: local.status,
          summary: local.summary,
          credits: "0",
          credit_tier: "local",
          command: local.command ?? null,
          docs: local.docs,
        };
        const { c } = app;
        app.print(data, () =>
          [
            `${c.bold(local.id)}  ${c.muted(local.command ?? "local CLI tool")}`,
            local.summary,
            "",
            kv(
              [
                ["Credits", "0 (runs locally in this CLI)"],
                ["Command", local.command],
                ["Docs", local.docs],
              ],
              c,
            ),
            ...(local.command ? ["", c.bold("Example"), `${local.command} --help`] : []),
          ].join("\n"),
        );
        return;
      }
      throw new CliError(`No API named ${id}.`, { exit: EXIT.invalidInput, code: "cli.unknown_api", fix: `Find one with fnchain search.` });
    }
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
        ...(first ? ["", c.bold("Example"), `fnchain call ${id} --data '${JSON.stringify(first)}'`] : []),
      ].join("\n");
    });
  });

async function readInput(p: { flags: Record<string, unknown> }, app: App): Promise<unknown> {
  const file = p.flags.file === undefined ? undefined : String(p.flags.file);
  let raw: string | null = null;
  if (p.flags.data !== undefined) raw = String(p.flags.data);
  else if (file === "-") {
    const chunks: Buffer[] = [];
    for await (const chunk of app.stdin) chunks.push(Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk));
    raw = Buffer.concat(chunks).toString("utf8");
  } else if (file) raw = readFileSync(file, "utf8");
  if (raw === null) throw usage("Give the input with --data '<json>', --file <path> (- for stdin) or --batch <file>.");
  try {
    return JSON.parse(raw);
  } catch {
    throw usage("The input is not valid JSON.");
  }
}

export const call = command<App>("call", "1.1.0")
  .summary("Call an API with JSON input and print its output.")
  .arg("api", "API id, like evm.tx.decode.")
  .flag("data", "string", "Input as JSON.", { short: "d" })
  .flag("file", "string", "Read the input from a JSON file, or - for stdin.", { short: "f" })
  .flag("batch", "string", "Call once per line of an NDJSON file (or - for stdin); print one result per line as each finishes.")
  .flag("concurrency", "number", "Calls in flight with --batch, 1 to 16.", { default: 4 })
  .flag("ordered", "boolean", "With --batch, print results in input order.")
  .flag("raw", "boolean", "Print the response body exactly as it arrives, streamed.")
  .flag("api-version", "string", "Major version to call (Fnchain-Version header).")
  .example(`fnchain call evm.amm.quote --data '{"model":"constant_product","amount_in":"1000","reserve_in":"10000","reserve_out":"10000"}'`)
  .example("fnchain call evm.tx.decode --batch txs.ndjson --concurrency 8 > decoded.ndjson")
  .handle(async (p, app) => {
    const id = p.args.api as string;
    const sources = ["data", "file", "batch"].filter((f) => p.flags[f] !== undefined);
    if (sources.length > 1) throw usage(`Use one of --data, --file or --batch, not ${sources.map((f) => `--${f}`).join(" and ")}.`);
    const found = findOp(await openapi(app), id);
    if (!found) {
      const local = await findLocal(app, id);
      if (local) {
        throw new CliError(`${id} runs locally in this CLI, not over HTTP.`, {
          exit: EXIT.invalidInput,
          code: "cli.local_tool",
          fix: local.command ? `Run ${local.command} --help.` : `Run fnchain describe ${id}.`,
        });
      }
      throw new CliError(`No API named ${id}.`, { exit: EXIT.invalidInput, code: "cli.unknown_api", fix: "Find one with fnchain search." });
    }
    const headers: Record<string, string> = p.flags["api-version"] ? { "Fnchain-Version": String(p.flags["api-version"]) } : {};
    if (p.flags.batch !== undefined) return batch(app, p, found, headers);
    const input = await readInput(p, app);
    const opts = { method: found.method, body: input, auth: "key" as const, headers, timeoutMs: 120_000, raw: true };
    const r = await app.api.open("api", found.path, opts);
    const meta = { request_id: r.headers.get("X-Request-Id"), credits_used: r.headers.get("X-Credits-Used"), credits_remaining: r.headers.get("X-Credits-Remaining"), api_version: r.headers.get("X-Api-Version") };
    if (r.status < 200 || r.status >= 300) {
      const text = await r.text();
      let data: unknown = text;
      try {
        data = JSON.parse(text);
      } catch {
        data = text;
      }
      throw fromApi(r.status, data);
    }
    if (!app.quiet && !app.json) app.err(app.c.muted(`${meta.request_id ?? ""} · ${meta.credits_used ?? "0"} credits${meta.credits_remaining ? ` · ${meta.credits_remaining} left` : ""}`));
    if (p.flags.raw && r.body) {
      // Streamed: each chunk goes out as it arrives, nothing is held in memory.
      for await (const chunk of r.body as unknown as AsyncIterable<Uint8Array>) app.write(chunk);
      return;
    }
    const text = await r.text();
    let output: unknown = text;
    try {
      output = JSON.parse(text);
    } catch {
      output = text;
    }
    app.out(JSON.stringify(app.json ? { output, meta } : output, null, 2));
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

// The command prints the deployment's status page (FNCHAIN_STATUS_URL, ADR-054) instead of asking a
// Worker; null when the deployment has none. 2.0.0 because the JSON output changed shape (DEC-074).
export const status = command<App>("status", "2.0.0")
  .summary("Show the link to the deployment's status page, if it has one.")
  .handle(async (_p, app) => {
    const page = statusPage(app.env);
    app.print(
      { status_page: page },
      () => (page ? `Uptime of every service: ${app.c.bold(page)}` : "This deployment has no status page (set FNCHAIN_STATUS_URL)."),
      () => page ?? "",
    );
  });

export default [search, describe, call, pricing, status];
