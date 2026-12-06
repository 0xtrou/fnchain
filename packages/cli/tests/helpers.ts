// Fakes for running the real CLI in-process: a credential store in memory, a server made of route
// handlers, and collected stdout and stderr.
import { Readable } from "node:stream";
import type { CredentialStore } from "../src/auth/keychain";
import { encode, type Tokens } from "../src/auth/tokens";
import { type Deps, run } from "../src/main";

export function memoryStore(initial: Record<string, string> = {}): CredentialStore & { data: Record<string, string>; reads: number } {
  const data = { ...initial };
  const s = {
    name: "Test store",
    data,
    reads: 0,
    get(account: string) {
      s.reads++;
      return data[account] ?? null;
    },
    set(account: string, secret: string) {
      data[account] = secret;
    },
    delete(account: string) {
      const had = account in data;
      delete data[account];
      return had;
    },
  };
  return s;
}

export const ACCOUNT = "token@127.0.0.1-8788";

export function tokens(over: Partial<Tokens> = {}): Tokens {
  return { access: "snapfzzo_access1", refresh: "snapfzzr_refresh1", expires_at: Date.now() + 3600_000, scopes: ["apis", "usage", "console"], signed_in_at: Date.now() - 60_000, ...over };
}

export const signedIn = (t: Tokens = tokens()) => memoryStore({ [ACCOUNT]: encode(t) });

export type Seen = { method: string; url: URL; headers: Headers; body: string | undefined; redirect?: RequestInit["redirect"] };
export type Route = (req: Seen) => Response | Promise<Response>;

export const json = (data: unknown, status = 200, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(data), { status, headers: { "Content-Type": "application/json", ...headers } });

export const apiError = (status: number, code: string, message = code, extra: Record<string, unknown> = {}) => json({ error: { code, message, ...extra } }, status);

/** A server from "METHOD host:port/path" keys (the query is ignored for matching). */
export function server(routes: Record<string, Route>) {
  const seen: Seen[] = [];
  const fetch = async (u: string, init: RequestInit): Promise<Response> => {
    const url = new URL(u);
    const req: Seen = { method: init.method ?? "GET", url, headers: new Headers(init.headers), body: init.body as string | undefined, redirect: init.redirect };
    seen.push(req);
    const key = `${req.method} ${url.host}${url.pathname}`;
    const route = routes[key] ?? Object.entries(routes).find(([k]) => k.endsWith("*") && key.startsWith(k.slice(0, -1)))?.[1];
    if (!route) return apiError(404, "test.no_route", key);
    return route(req);
  };
  return { fetch, seen };
}

export const HOST = { auth: "127.0.0.1:8788", billing: "127.0.0.1:8789", read: "127.0.0.1:8790", api: "127.0.0.1:8787", site: "127.0.0.1:3000", status: "127.0.0.1:8794" };

export type Run = { code: number; out: string; err: string; stdout: string[] };

export async function cli(argv: string[], o: Omit<Partial<Deps>, "stdin"> & { stdin?: string | NodeJS.ReadableStream } = {}): Promise<Run> {
  const out: string[] = [];
  const err: string[] = [];
  const raw: string[] = [];
  const stdin = typeof o.stdin === "string" ? Readable.from([o.stdin]) : (o.stdin ?? Readable.from([]));
  const code = await run(argv, {
    env: { SNAPFZZ_ENV: "local", SNAPFZZ_NO_CACHE: "1", SNAPFZZ_NO_BROWSER: "1", ...o.env },
    out: (s) => out.push(s),
    err: (s) => err.push(s),
    write: (c) => raw.push(typeof c === "string" ? c : Buffer.from(c).toString("utf8")),
    isTTY: o.isTTY ?? false,
    fetch: o.fetch,
    store: o.store ?? (() => memoryStore()),
    open: o.open ?? (() => false),
    sleep: o.sleep ?? (async () => {}),
    onSignal: o.onSignal,
    cache: o.cache,
    stdin,
  });
  return { code, out: out.join("\n"), err: err.join("\n"), stdout: raw.length ? raw : out };
}
