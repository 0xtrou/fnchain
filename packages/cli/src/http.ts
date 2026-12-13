// One client for every origin. Signed-in calls send the CLI's OAuth token and refresh it when it is
// about to expire, or once when the server says it expired. Errors become CliError with an exit code.
// Redirects are never followed, so a token is only ever sent to the origin it was meant for. Strings
// in answers are scrubbed of terminal control characters (safe.ts) unless the caller asks for `raw`.
import { type Tokens, TokenStore, envToken, needsRefresh, notSignedIn } from "./auth/tokens";
import { type DocCache, FRESH_MS, noCache } from "./cache";
import { CLIENT_ID, type Origins } from "./config";
import { KeychainError } from "./auth/keychain";
import { CliError, EXIT, fromApi } from "./errors";
import { scrub } from "./safe";
import { VERSION } from "./version";

export type Fetch = (url: string, init: RequestInit) => Promise<Response>;
export type Auth = "user" | "none" | "key";
export type CallOptions = {
  method?: string;
  body?: unknown;
  form?: Record<string, string>;
  auth?: Auth;
  headers?: Record<string, string>;
  timeoutMs?: number;
  /** Keep strings exactly as sent (for `fnchain call` output). */
  raw?: boolean;
  signal?: AbortSignal;
};
export type Reply<T> = { status: number; headers: Headers; data: T };

type ErrorBody = { error?: { code?: string } };
const RETRY_STATUS = new Set([429, 502, 503]);

/** Seconds from Retry-After (number or HTTP date), capped. */
export function retryAfter(h: Headers, now = Date.now(), capS = 30): number | null {
  const v = h.get("Retry-After");
  if (!v) return null;
  const n = Number(v);
  const s = Number.isFinite(n) ? n : (Date.parse(v) - now) / 1000;
  return Number.isFinite(s) ? Math.min(Math.max(0, s), capS) : null;
}

export class Api {
  constructor(
    readonly origins: Origins,
    readonly tokens: TokenStore | null,
    private readonly fetchImpl: Fetch = (u, i) => fetch(u, i),
    private readonly env: NodeJS.ProcessEnv = process.env,
    private readonly cache: DocCache = noCache,
    private readonly sleep: (ms: number) => Promise<void> = (ms) => new Promise((r) => setTimeout(r, ms)),
  ) {}

  /** A valid access token: FNCHAIN_TOKEN, or the stored one, refreshed when needed. */
  async accessToken(force = false): Promise<string> {
    const fromEnv = envToken(this.env);
    if (fromEnv) return fromEnv;
    if (!this.tokens) throw notSignedIn();
    const t = this.tokens.load();
    if (!t) throw notSignedIn();
    if (!force && !needsRefresh(t)) return t.access;
    return (await this.refresh(t.access)).access;
  }

  /** Refresh under the lock. If another process already refreshed, use its tokens. */
  async refresh(seenAccess: string): Promise<Tokens> {
    const store = this.tokens;
    if (!store) throw notSignedIn();
    return store.locked(async () => {
      const current = store.load(true);
      if (!current) throw notSignedIn();
      if (current.access !== seenAccess && !needsRefresh(current)) return current;
      const r = await this.request("auth", "/oauth/token", {
        auth: "none",
        form: { grant_type: "refresh_token", refresh_token: current.refresh, client_id: CLIENT_ID },
      });
      const data = await body(r, true);
      if (r.status !== 200) {
        if (r.status === 400 || r.status === 401) {
          store.clear();
          throw new CliError("Your sign-in ended (it expired or the CLI was disconnected).", { exit: EXIT.unauthorized, code: "cli.signed_out", fix: "Run fnchain auth login." });
        }
        throw fromApi(r.status, data);
      }
      const next = tokensFrom(data as TokenReply, current.signed_in_at);
      store.save(next);
      return next;
    });
  }

  /** One request, no retries; the body is left unread. */
  private async request(origin: keyof Origins, path: string, o: CallOptions, token?: string): Promise<Response> {
    const headers: Record<string, string> = { Accept: "application/json", "User-Agent": `fnchain-cli/${VERSION}`, ...o.headers };
    let payload: string | undefined;
    if (o.form) {
      headers["Content-Type"] = "application/x-www-form-urlencoded";
      payload = new URLSearchParams(o.form).toString();
    } else if (o.body !== undefined) {
      headers["Content-Type"] = "application/json";
      payload = JSON.stringify(o.body);
    }
    if (token) headers.Authorization = `Bearer ${token}`;
    const url = `${this.origins[origin]}${path}`;
    const timeout = AbortSignal.timeout(o.timeoutMs ?? 30_000);
    const signal = o.signal ? AbortSignal.any([o.signal, timeout]) : timeout;
    try {
      return await this.fetchImpl(url, { method: o.method ?? (payload === undefined ? "GET" : "POST"), headers, body: payload, signal, redirect: "manual" });
    } catch (e) {
      if (o.signal && (o.signal as { aborted?: boolean }).aborted) throw new CliError("Stopped.", { code: "cli.interrupted" });
      const reason = e instanceof Error && e.name === "TimeoutError" ? "did not answer in time" : "could not be reached";
      throw new CliError(`${new URL(url).host} ${reason}.`, { code: "cli.network", fix: "Check your connection and try again." });
    }
  }

  /**
   * Send with the right credential, refresh once on an expired token, and wait out one 429 or 503 on
   * a GET when the server says how long (Retry-After up to 10 s). The body is left for the caller.
   */
  async open(origin: keyof Origins, path: string, o: CallOptions = {}): Promise<Response> {
    const mode = o.auth ?? "user";
    const key = mode === "key" ? this.env.FNCHAIN_API_KEY : undefined;
    let token: string | undefined;
    if (mode !== "none") {
      try {
        token = key || (await this.accessToken());
      } catch (e) {
        throw headless(e, mode === "key");
      }
    }
    let r = await this.request(origin, path, o, token);
    if (r.status === 401 && !key && mode !== "none" && !envToken(this.env)) {
      const peek = (await body(r.clone() as Response, true)) as ErrorBody;
      if (peek?.error?.code === "identity.invalid_token") {
        token = await this.accessToken(true);
        r = await this.request(origin, path, o, token);
      }
    }
    const method = (o.method ?? (o.body === undefined && !o.form ? "GET" : "POST")).toUpperCase();
    const wait = RETRY_STATUS.has(r.status) && method === "GET" ? retryAfter(r.headers) : null;
    if (wait !== null && wait <= 10) {
      await r.body?.cancel();
      await this.sleep(wait * 1000);
      r = await this.request(origin, path, o, token);
    }
    return r;
  }

  /** Call an endpoint and read the JSON answer. `auth: "key"` uses FNCHAIN_API_KEY when set. */
  async call<T>(origin: keyof Origins, path: string, o: CallOptions = {}): Promise<Reply<T>> {
    const r = await this.open(origin, path, o);
    const data = await body(r, o.raw);
    if (r.status < 200 || r.status >= 300) throw fromApi(r.status, data);
    return { status: r.status, headers: r.headers, data: data as T };
  }

  async get<T>(origin: keyof Origins, path: string, auth: Auth = "user"): Promise<T> {
    return (await this.call<T>(origin, path, { auth })).data;
  }
  async send<T>(origin: keyof Origins, path: string, method: string, payload?: unknown, headers?: Record<string, string>): Promise<T> {
    return (await this.call<T>(origin, path, { method, body: payload, headers })).data;
  }

  /**
   * A public document through the disk cache: fresh copies are used as they are, older ones are
   * checked with If-None-Match, and a stale copy is used when the site cannot be reached.
   */
  async doc<T>(origin: keyof Origins, path: string, onStale?: (ageMs: number) => void): Promise<T> {
    const url = `${this.origins[origin]}${path}`;
    const hit = this.cache.get(url);
    const now = Date.now();
    if (hit && now - hit.fetched_at < FRESH_MS) return scrub(JSON.parse(hit.body) as T);
    let r: Response;
    try {
      r = await this.open(origin, path, { auth: "none", headers: hit?.etag ? { "If-None-Match": hit.etag } : {} });
    } catch (e) {
      if (!hit) throw e;
      onStale?.(now - hit.fetched_at);
      return scrub(JSON.parse(hit.body) as T);
    }
    if (r.status === 304 && hit) {
      await r.body?.cancel();
      this.cache.put({ ...hit, fetched_at: now });
      return scrub(JSON.parse(hit.body) as T);
    }
    const text = await r.text();
    if (r.status !== 200) throw fromApi(r.status, parse(text));
    const data = parse(text);
    if (typeof data === "string") throw new CliError(`${new URL(url).host} sent ${path} in an unexpected format.`, { code: "cli.bad_document" });
    this.cache.put({ url, etag: r.headers.get("ETag"), fetched_at: now, body: text });
    return scrub(data as T);
  }
}

const KEY_HINT = "Set FNCHAIN_API_KEY to an API key (create one on the /app/keys page of your deployment)";

/**
 * Not signed in, or no credential store (a container, CI, SSH without a keyring): say which
 * environment variable works instead. Exit 3 either way, so an agent can branch on it.
 */
function headless(e: unknown, keyWorks: boolean): unknown {
  if (e instanceof KeychainError) {
    return new CliError(`No credential store: ${e.message}`, {
      exit: EXIT.unauthorized,
      code: "cli.credential_store",
      fix: keyWorks ? `${KEY_HINT}, or FNCHAIN_TOKEN to a CLI token.` : "Set FNCHAIN_TOKEN to a CLI token, or start a keyring (GNOME Keyring, KWallet) and run fnchain auth login.",
    });
  }
  if (keyWorks && e instanceof CliError && e.code === "cli.not_signed_in") {
    return new CliError(e.message, { exit: EXIT.unauthorized, code: e.code, fix: `${KEY_HINT}, or run fnchain auth login.` });
  }
  return e;
}

function parse(text: string): unknown {
  if (!text) return text;
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

async function body(r: Response, raw = false): Promise<unknown> {
  const data = parse(await r.text());
  return raw ? data : scrub(data);
}

export type TokenReply = { access_token: string; refresh_token: string; expires_in: number; scope?: string };

export function tokensFrom(r: TokenReply, signedInAt = Date.now()): Tokens {
  if (!r || typeof r.access_token !== "string" || typeof r.refresh_token !== "string") throw new CliError("The sign-in server sent an unexpected answer.");
  return {
    access: r.access_token,
    refresh: r.refresh_token,
    expires_at: Date.now() + Math.max(0, Number(r.expires_in) || 3600) * 1000,
    scopes: (r.scope ?? "").split(" ").filter(Boolean),
    signed_in_at: signedInAt,
  };
}

export const q = (params: Record<string, string | number | boolean | undefined>) => {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== "") p.set(k, String(v));
  const s = p.toString();
  return s ? `?${s}` : "";
};
export const enc = encodeURIComponent;
