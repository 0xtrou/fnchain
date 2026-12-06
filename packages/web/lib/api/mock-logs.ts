// Mock of the audit log (ADR-031): a fixed set of requests with their request and response,
// filtered, sorted and paged the way the read Worker does it.
import { catalog } from "../config";
import { toMc } from "../credits";
import { ApiError } from "./errors";
import type { ApiKey, Backend, LogChannel, LogDetail, LogFacet, LogMessage, LogQuery, LogRow } from "./types";

type Entry = { row: LogRow; request: LogMessage; response: LogMessage };
const RETENTION_DAYS = 365;
const DAY = 86_400_000;
const CODES: Record<number, { code: string; message: string }> = {
  400: { code: "evm.invalid_hex", message: "`tx` is not valid hex." },
  422: { code: "invalid_input", message: "A field is missing or has the wrong type." },
  429: { code: "rate_limited", message: "Too many requests. Wait and try again." },
  503: { code: "upstream_unavailable", message: "The API could not answer. Try again." },
};
const SAMPLE_TX = "0x02f8730181a48459682f008459682f0e82520894d8da6bf26964af9d7eed9e03e53415d37aa9604587038d7ea4c6800080c001a0";

function seeded(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

function body(value: unknown, extra: Partial<LogMessage["body"]> = {}): LogMessage["body"] {
  const text = JSON.stringify(value);
  return { text, bytes: text.length, ...extra };
}

function entry(i: number, now: number, keys: ApiKey[], r: () => number): Entry {
  const apis = catalog.filter((a) => ["evm.tx.decode", "evm.sig.verify", "solana.tx.optimize", "solana.amm.quote", "multi.tx.build", "solana.fee.priority"].includes(a.id));
  const api = apis[Math.floor(r() * apis.length)]!;
  const key = keys[Math.floor(r() * keys.length)]!;
  const roll = r();
  const status = roll < 0.86 ? 200 : roll < 0.92 ? 400 : roll < 0.95 ? 422 : roll < 0.97 ? 429 : 503;
  const ok = status === 200;
  const channel: LogChannel = r() < 0.7 ? "http" : r() < 0.8 ? "mcp" : "x402";
  const id = `req_${Math.floor(r() * 2 ** 40).toString(36).padStart(8, "0")}${i.toString(36)}`;
  const ts = new Date(now - 45_000 - i * Math.floor(60_000 + r() * 900_000)).toISOString();
  const path = (api as { endpoint?: string }).endpoint?.split(" ").pop() ?? `/v1/${api.id.replaceAll(".", "/")}`;
  const method = "POST";
  const input = { chain_id: 1, tx: SAMPLE_TX };
  const err = CODES[status];
  const out = ok
    ? { decoded: { type: "eip1559", chain_id: 1, nonce: 420 + i, to: "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045", value: "1000000000000000" } }
    : { error: { type: "invalid_input", code: err?.code, message: err?.message, retryable: status >= 429, request_id: id } };
  const big = i % 17 === 5;
  const responseBody = big
    ? body({ items: Array.from({ length: 400 }, (_, n) => ({ n, hash: `0x${(n * 7919).toString(16).padStart(64, "0")}` })) }, { truncated: true, bytes: 61_240 })
    : body(out);
  const redacted = i % 23 === 7;
  const requestBody = redacted ? body({ ...input, note: "[redacted: private key]" }, { redacted: true }) : body(input);
  return {
    row: {
      request_id: id, ts, mode: key.mode, method, path, api_id: api.id, api_version: 1, key_id: key.id, status,
      error_code: ok ? null : (err?.code ?? null), credits: ok ? toMc(api.credits_per_call ?? "0.001") : 0,
      latency_ms: 6 + Math.floor(r() * (ok ? 80 : 220)), channel, has_exchange: true,
    },
    request: {
      method, path,
      headers: { "content-type": "application/json", "user-agent": channel === "mcp" ? "snapfzz-mcp/0.1" : "agent/2.1", accept: "application/json", "snapfzz-version": "2026-12-01" },
      body: requestBody,
    },
    response: {
      status,
      headers: { "content-type": "application/json", "x-request-id": id, "x-credits-used": ok ? String(api.credits_per_call ?? "0.001") : "0", "x-api-version": `${api.id}@1.0.0`, "cache-control": "no-store" },
      body: responseBody,
    },
  };
}

const classOf = (status: number) => `${Math.floor(status / 100)}xx`;
const matches = (e: Entry, q: LogQuery, skip?: string) => {
  const r = e.row;
  if (q.from !== undefined && Date.parse(r.ts) < q.from) return false;
  if (q.to !== undefined && Date.parse(r.ts) >= q.to) return false;
  if (q.q) {
    const t = q.q.toLowerCase();
    if (!r.request_id.toLowerCase().startsWith(t) && !r.path.toLowerCase().includes(t)) return false;
  }
  if (skip !== "mode" && q.mode?.length && !q.mode.includes(r.mode)) return false;
  if (skip !== "api" && q.api?.length && !q.api.includes(r.api_id)) return false;
  if (skip !== "key" && q.key?.length && !q.key.includes(r.key_id)) return false;
  if (skip !== "channel" && q.channel?.length && !q.channel.includes(r.channel)) return false;
  if (skip !== "status" && q.status?.length && !q.status.some((s) => (s.endsWith("xx") ? classOf(r.status) === s : String(r.status) === s))) return false;
  return true;
};

const sortValue = (r: LogRow, k: NonNullable<LogQuery["sort"]>): string | number =>
  ({ ts: Date.parse(r.ts), latency_ms: r.latency_ms, credits: r.credits, status: r.status, api_id: r.api_id, request_id: r.request_id, method: r.method, path: r.path, key: r.key_id, channel: r.channel, mode: r.mode })[k];

function facet(rows: Entry[], pick: (r: LogRow) => string): LogFacet {
  const m = new Map<string, number>();
  for (const e of rows) m.set(pick(e.row), (m.get(pick(e.row)) ?? 0) + 1);
  return [...m].map(([value, count]) => ({ value, count })).sort((a, b) => b.count - a.count || a.value.localeCompare(b.value));
}

export function createLogsMock(clock: () => Date, authed: (token: string) => void, keys: () => ApiKey[]): Pick<Backend, "logs" | "logDetail" | "logsExport"> {
  let cache: Entry[] | null = null;
  const all = () => {
    if (!cache) {
      const r = seeded(31);
      const usable = keys().filter((k) => !k.revoked_at);
      cache = Array.from({ length: 160 }, (_, i) => entry(i, clock().getTime(), usable, r));
    }
    return cache;
  };
  return {
    async logs(token, q) {
      authed(token);
      const floor = clock().getTime() - RETENTION_DAYS * DAY;
      const base = all().filter((e) => Date.parse(e.row.ts) >= floor);
      const rows = base.filter((e) => matches(e, q));
      const sort = q.sort ?? "ts";
      const sign = q.dir === "asc" ? 1 : -1;
      rows.sort((a, b) => {
        const x = sortValue(a.row, sort), y = sortValue(b.row, sort);
        const c = x < y ? -1 : x > y ? 1 : 0;
        return (c || (a.row.request_id < b.row.request_id ? -1 : 1)) * sign;
      });
      const limit = q.limit ?? 50;
      const start = q.cursor ? Number(q.cursor) : 0;
      const page = rows.slice(start, start + limit);
      const next = start + limit < rows.length ? String(start + limit) : null;
      const of = (skip: string) => base.filter((e) => matches(e, q, skip));
      return {
        rows: page.map((e) => ({ ...e.row })),
        next_cursor: next,
        total: rows.length,
        facets: {
          api: facet(of("api"), (r) => r.api_id),
          status: facet(of("status"), (r) => classOf(r.status)),
          key: facet(of("key"), (r) => r.key_id),
          channel: facet(of("channel"), (r) => r.channel),
          mode: facet(of("mode"), (r) => r.mode),
        },
        retention_days: RETENTION_DAYS,
      };
    },
    async logsExport(token) {
      authed(token);
      const lines = all().map((e) => JSON.stringify({ request_id: e.row.request_id, ts: e.row.ts, api_id: e.row.api_id, status: e.row.status, request: e.request, response: e.response }));
      return new Response(lines.map((l) => `${l}\n`).join(""), { headers: { "Content-Type": "application/x-ndjson" } });
    },
    async logDetail(token, id): Promise<LogDetail> {
      authed(token);
      const e = all().find((x) => x.row.request_id === id);
      if (!e) throw new ApiError(404, { type: "not_found", code: "usage.log_not_found", message: "No request with this id in the last year." });
      return { log: { ...e.row, tier: "instant", colo: "SIN", pricing_version: "p1" }, request: e.request, response: e.response };
    },
  };
}
