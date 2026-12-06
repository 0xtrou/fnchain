// One client for every origin. Signed-in calls send the CLI's OAuth token and refresh it when it is
// about to expire, or once when the server says it expired. Errors become CliError with an exit code.
import { type Tokens, TokenStore, envToken, needsRefresh, notSignedIn } from "./auth/tokens";
import { CLIENT_ID, type Origins } from "./config";
import { CliError, EXIT, fromApi } from "./errors";
import { VERSION } from "./version";

export type Fetch = (url: string, init: RequestInit) => Promise<Response>;
export type Auth = "user" | "none" | "key";
export type CallOptions = { method?: string; body?: unknown; form?: Record<string, string>; auth?: Auth; headers?: Record<string, string>; timeoutMs?: number };
export type Reply<T> = { status: number; headers: Headers; data: T };

export class Api {
  constructor(
    readonly origins: Origins,
    readonly tokens: TokenStore | null,
    private readonly fetchImpl: Fetch = (u, i) => fetch(u, i),
    private readonly env: NodeJS.ProcessEnv = process.env,
  ) {}

  /** A valid access token: SNAPFZZ_TOKEN, or the stored one, refreshed when needed. */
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
      const current = store.load();
      if (!current) throw notSignedIn();
      if (current.access !== seenAccess && !needsRefresh(current)) return current;
      const r = await this.raw("auth", "/oauth/token", {
        auth: "none",
        form: { grant_type: "refresh_token", refresh_token: current.refresh, client_id: CLIENT_ID },
      });
      if (r.status !== 200) {
        if (r.status === 400 || r.status === 401) {
          store.clear();
          throw new CliError("Your sign-in ended (it expired or the CLI was disconnected).", { exit: EXIT.unauthorized, code: "cli.signed_out", fix: "Run snapfzz auth login." });
        }
        throw fromApi(r.status, r.data);
      }
      const next = tokensFrom(r.data as TokenReply, current.signed_in_at);
      store.save(next);
      return next;
    });
  }

  private async raw(origin: keyof Origins, path: string, o: CallOptions, token?: string): Promise<Reply<unknown>> {
    const headers: Record<string, string> = { Accept: "application/json", "User-Agent": `snapfzz-cli/${VERSION}`, ...o.headers };
    let body: string | undefined;
    if (o.form) {
      headers["Content-Type"] = "application/x-www-form-urlencoded";
      body = new URLSearchParams(o.form).toString();
    } else if (o.body !== undefined) {
      headers["Content-Type"] = "application/json";
      body = JSON.stringify(o.body);
    }
    if (token) headers.Authorization = `Bearer ${token}`;
    const url = `${this.origins[origin]}${path}`;
    let res: Response;
    try {
      res = await this.fetchImpl(url, { method: o.method ?? (body === undefined ? "GET" : "POST"), headers, body, signal: AbortSignal.timeout(o.timeoutMs ?? 30_000), redirect: "manual" });
    } catch (e) {
      const reason = e instanceof Error && e.name === "TimeoutError" ? "did not answer in time" : "could not be reached";
      throw new CliError(`${new URL(url).host} ${reason}.`, { code: "cli.network", fix: "Check your connection and try again." });
    }
    const text = await res.text();
    let data: unknown = text;
    if (text) {
      try {
        data = JSON.parse(text);
      } catch {
        data = text;
      }
    }
    return { status: res.status, headers: res.headers, data };
  }

  /** Call an endpoint. `auth: "key"` uses SNAPFZZ_API_KEY when set, else the signed-in token. */
  async call<T>(origin: keyof Origins, path: string, o: CallOptions = {}): Promise<Reply<T>> {
    const mode = o.auth ?? "user";
    const key = mode === "key" ? this.env.SNAPFZZ_API_KEY : undefined;
    let token = mode === "none" ? undefined : key || (await this.accessToken());
    let r = await this.raw(origin, path, o, token);
    const expired = r.status === 401 && (r.data as { error?: { code?: string } })?.error?.code === "identity.invalid_token";
    if (expired && !key && mode !== "none" && !envToken(this.env)) {
      token = await this.accessToken(true);
      r = await this.raw(origin, path, o, token);
    }
    if (r.status < 200 || r.status >= 300) throw fromApi(r.status, r.data);
    return r as Reply<T>;
  }

  async get<T>(origin: keyof Origins, path: string, auth: Auth = "user"): Promise<T> {
    return (await this.call<T>(origin, path, { auth })).data;
  }
  async send<T>(origin: keyof Origins, path: string, method: string, body?: unknown, headers?: Record<string, string>): Promise<T> {
    return (await this.call<T>(origin, path, { method, body, headers })).data;
  }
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
