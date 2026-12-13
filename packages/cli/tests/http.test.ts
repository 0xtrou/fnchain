import { describe, expect, test } from "bun:test";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { TokenStore } from "../src/auth/tokens";
import { diskCache } from "../src/cache";
import { foreign, origins } from "../src/config";
import { CliError, EXIT } from "../src/errors";
import { Api, retryAfter } from "../src/http";
import { HOST, apiError, json, memoryStore, server, signedIn, tokens } from "./helpers";

const local = origins({ FNCHAIN_ENV: "local" });
const tmp = () => mkdtempSync(join(tmpdir(), "sfz-"));
const store = (m = signedIn()) => new TokenStore(m, "token@127.0.0.1-8788", tmp());

async function rejects(p: Promise<unknown>): Promise<CliError> {
  try {
    await p;
  } catch (e) {
    expect(e).toBeInstanceOf(CliError);
    return e as CliError;
  }
  throw new Error("expected an error");
}

describe("signed-in calls", () => {
  test("send the stored token, never follow redirects", async () => {
    const s = server({ [`GET ${HOST.auth}/v1/me`]: () => json({ ok: 1 }) });
    await new Api(local, store(), s.fetch, {}).get<unknown>("auth", "/v1/me");
    expect(s.seen[0]!.headers.get("authorization")).toBe("Bearer fnchaino_access1");
    expect(s.seen[0]!.redirect).toBe("manual");
    expect(s.seen[0]!.headers.get("user-agent")).toMatch(/^fnchain-cli\//);
  });
  test("a token about to expire is refreshed first and saved", async () => {
    const m = signedIn(tokens({ expires_at: Date.now() + 10_000 }));
    const s = server({
      [`POST ${HOST.auth}/oauth/token`]: (r) => {
        expect(new URLSearchParams(r.body).get("grant_type")).toBe("refresh_token");
        expect(new URLSearchParams(r.body).get("refresh_token")).toBe("fnchainr_refresh1");
        return json({ access_token: "fnchaino_access2", refresh_token: "fnchainr_refresh2", expires_in: 3600, scope: "apis usage console" });
      },
      [`GET ${HOST.auth}/v1/me`]: (r) => json({ token: r.headers.get("authorization") }),
    });
    const ts = store(m);
    const me = await new Api(local, ts, s.fetch, {}).get<{ token: string }>("auth", "/v1/me");
    expect(me.token).toBe("Bearer fnchaino_access2");
    expect(ts.load(true)?.refresh).toBe("fnchainr_refresh2");
  });
  test("an expired token is refreshed once on invalid_token", async () => {
    let n = 0;
    const s = server({
      [`POST ${HOST.auth}/oauth/token`]: () => json({ access_token: "fnchaino_new", refresh_token: "fnchainr_new", expires_in: 3600 }),
      [`GET ${HOST.read}/v1/usage`]: (r) => (n++ === 0 ? apiError(401, "identity.invalid_token") : json({ by: r.headers.get("authorization") })),
    });
    expect(await new Api(local, store(), s.fetch, {}).get<unknown>("read", "/v1/usage")).toEqual({ by: "Bearer fnchaino_new" });
  });
  test("a refused refresh signs out and clears the store", async () => {
    const m = signedIn(tokens({ expires_at: Date.now() - 1 }));
    const s = server({ [`POST ${HOST.auth}/oauth/token`]: () => apiError(400, "invalid_grant") });
    const e = await rejects(new Api(local, store(m), s.fetch, {}).get<unknown>("auth", "/v1/me"));
    expect(e.code).toBe("cli.signed_out");
    expect(e.exit).toBe(EXIT.unauthorized);
    expect(Object.keys(m.data)).toHaveLength(0);
  });
  test("FNCHAIN_TOKEN wins and is never refreshed; FNCHAIN_API_KEY for API calls", async () => {
    const s = server({ [`GET ${HOST.auth}/v1/me`]: (r) => json({ a: r.headers.get("authorization") }), [`POST ${HOST.api}/v1/x`]: (r) => json({ a: r.headers.get("authorization") }) });
    const api = new Api(local, null, s.fetch, { FNCHAIN_TOKEN: "fnchaino_env", FNCHAIN_API_KEY: "sk_test_k" });
    expect(await api.get<unknown>("auth", "/v1/me")).toEqual({ a: "Bearer fnchaino_env" });
    expect((await api.call<unknown>("api", "/v1/x", { body: {}, auth: "key" })).data).toEqual({ a: "Bearer sk_test_k" });
  });
  test("not signed in", async () => {
    expect((await rejects(new Api(local, store(memoryStore()), server({}).fetch, {}).get<unknown>("auth", "/v1/me"))).code).toBe("cli.not_signed_in");
  });
});

describe("errors and retries", () => {
  test("platform errors keep their code and map to exit codes", async () => {
    const s = server({ [`GET ${HOST.billing}/v1/billing`]: () => apiError(402, "billing.insufficient_credits", "Top up", { pay_url: "https://x" }) });
    const e = await rejects(new Api(local, store(), s.fetch, {}).get<unknown>("billing", "/v1/billing"));
    expect(e.exit).toBe(EXIT.insufficientCredits);
    expect(e.body?.pay_url).toBe("https://x");
  });
  test("a GET waits out one 429 with Retry-After; a POST does not", async () => {
    let n = 0;
    const slept: number[] = [];
    const s = server({
      [`GET ${HOST.read}/v1/usage`]: () => (n++ === 0 ? new Response("{}", { status: 429, headers: { "Retry-After": "2" } }) : json({ ok: true })),
      [`POST ${HOST.auth}/v1/keys`]: () => new Response("{}", { status: 429, headers: { "Retry-After": "1" } }),
    });
    const api = new Api(local, store(), s.fetch, {}, undefined, async (ms) => void slept.push(ms));
    expect(await api.get<unknown>("read", "/v1/usage")).toEqual({ ok: true });
    expect(slept).toEqual([2000]);
    expect((await rejects(api.send("auth", "/v1/keys", "POST", {}))).exit).toBe(EXIT.rateLimited);
  });
  test("Retry-After as seconds or a date, capped", () => {
    expect(retryAfter(new Headers({ "Retry-After": "5" }))).toBe(5);
    expect(retryAfter(new Headers({ "Retry-After": "999" }))).toBe(30);
    expect(retryAfter(new Headers({ "Retry-After": new Date(Date.now() + 3000).toUTCString() }))).toBeGreaterThan(1);
    expect(retryAfter(new Headers())).toBeNull();
  });
  test("network failures name the host", async () => {
    const api = new Api(local, store(), async () => Promise.reject(new TypeError("fetch failed")), {});
    const e = await rejects(api.get<unknown>("auth", "/v1/me"));
    expect(e.code).toBe("cli.network");
    expect(e.message).toContain("127.0.0.1:8788");
  });
  test("strings are scrubbed unless raw", async () => {
    const s = server({ [`GET ${HOST.auth}/v1/keys`]: () => json({ name: "evil\x1b]0;x\x07" }) });
    const api = new Api(local, store(), s.fetch, {});
    expect(await api.get<unknown>("auth", "/v1/keys")).toEqual({ name: "evil]0;x" });
    expect((await api.call<unknown>("auth", "/v1/keys", { raw: true })).data).toEqual({ name: "evil\x1b]0;x\x07" });
  });
});

describe("public documents", () => {
  test("cached on disk, revalidated with ETag, stale when offline", async () => {
    let hits = 0;
    let offline = false;
    const fetch = async (_u: string, init: RequestInit) => {
      if (offline) throw new TypeError("offline");
      hits++;
      const etag = new Headers(init.headers).get("if-none-match");
      if (etag === '"v1"') return new Response(null, { status: 304 });
      expect(new Headers(init.headers).get("authorization")).toBeNull();
      return json({ paths: {} }, 200, { ETag: '"v1"' });
    };
    const cache = diskCache(tmp());
    const api = new Api(local, null, fetch, {}, cache);
    expect(await api.doc<unknown>("site", "/openapi.json")).toEqual({ paths: {} });
    expect(await api.doc<unknown>("site", "/openapi.json")).toEqual({ paths: {} });
    expect(hits).toBe(1);
    const url = `${local.site}/openapi.json`;
    cache.put({ ...cache.get(url)!, fetched_at: 0 });
    expect(await api.doc<unknown>("site", "/openapi.json")).toEqual({ paths: {} });
    expect(hits).toBe(2);
    cache.put({ ...cache.get(url)!, fetched_at: 0 });
    offline = true;
    let stale = -1;
    expect(await api.doc<unknown>("site", "/openapi.json", (ms) => (stale = ms))).toEqual({ paths: {} });
    expect(stale).toBeGreaterThan(0);
  });
});

describe("origins", () => {
  test("the local stack by default (no built-in host), https only elsewhere", () => {
    expect(origins({}).auth).toBe("http://127.0.0.1:8788");
    expect(local.auth).toBe("http://127.0.0.1:8788");
    expect(() => origins({ FNCHAIN_AUTH_ORIGIN: "http://evil.invalid" })).toThrow(/https/);
    expect(origins({ FNCHAIN_AUTH_ORIGIN: "https://auth.staging.localhost/" }).auth).toBe("https://auth.staging.localhost");
  });
  test("hosts outside the deployment's domain are reported", () => {
    const env = { FNCHAIN_SITE_ORIGIN: "https://chain.localhost", FNCHAIN_API_ORIGIN: "https://proxy.other.invalid", FNCHAIN_AUTH_ORIGIN: "https://auth.chain.localhost" };
    expect(foreign(origins(env), env)).toEqual([{ name: "FNCHAIN_API_ORIGIN", host: "proxy.other.invalid" }]);
  });
  test("a self-hosted domain is the deployment's own", () => {
    const env = { FNCHAIN_SITE_ORIGIN: "https://www.chain.localhost", FNCHAIN_API_ORIGIN: "https://api.chain.localhost" };
    expect(foreign(origins(env), env)).toEqual([]);
  });
});
