// The web guard (ADR-033): signatures, fingerprint, decision table, snapshot
// and the signed report. Ported from th.legal's guard tests; the fingerprint
// and signature goldens are shared with packages/security/core.
import { beforeEach, describe, expect, test } from "bun:test";
import catalog from "@snapfzz-api/catalog/apis.json";
import { createSnapshot, guardRequest, report, signInternal, SNAPSHOT_TTL_MS, type SecurityBindings } from "../lib/security/edge";
import { fingerprint, isBrowserLike } from "../lib/security/fingerprint";
import { decide, DEFAULT_SETTINGS, lookupOf, parseBanList, redactedPath, resetGuardState, type Lookup, type SecurityEvent } from "../lib/security/guard";
import { matchSevereSignature, normalizePath } from "../lib/security/signatures";

const H = "https://snapfzz.com";
const IP = "198.51.100.7";
const T0 = 1_800_000_000_000;
const BROWSER = { "user-agent": "Mozilla/5.0 Chrome/126", "sec-fetch-mode": "navigate", "sec-ch-ua": '"Chrome"' };
const id = (path: string) => matchSevereSignature(`${H}${path}`)?.id ?? null;
const req = (path: string, headers: Record<string, string> = {}) => new Request(`${H}${path}`, { headers: { "cf-connecting-ip": IP, ...headers } });
const bans = (o: Partial<{ ips: string[]; fps: string[]; hard_ban: boolean; auto_watch: boolean }> = {}): Lookup =>
  lookupOf({ ips: o.ips ?? [], fps: o.fps ?? [], settings: { hard_ban: o.hard_ban ?? false, auto_watch: o.auto_watch ?? true } });
let n = 0;
const run = (r: Request, b: Lookup = bans(), now = T0) => decide({ request: r, cf: undefined, bans: b, now, newId: () => `sev_${++n}` });

beforeEach(() => resetGuardState());

describe("signatures", () => {
  const positives: [string, string][] = [
    ["/.env", "dotenv"], ["/app/.env.production", "dotenv"], ["/.git/config", "vcs"], ["/.aws/credentials", "credentials"],
    ["/.npmrc", "credentials"], ["/config.json", "credentials"], ["/id_rsa", "private-key"], ["/server.pem", "private-key"],
    ["/index.php", "php"], ["/a.php7", "php"], ["/wp-login.php", "php"], ["/wp-admin/", "wordpress"], ["/xmlrpc", "wordpress"],
    ["/phpmyadmin/", "db-admin"], ["/cgi-bin/test", "cgi"], ["/login.aspx", "server-stack"], ["/actuator/env", "server-stack"],
    ["/server-status", "server-files"], ["/vendor/phpunit/x", "exploit-path"], ["/shell", "exploit-path"], ["/site.sql", "dump"],
    ["/backup.zip", "dump"], ["/etc/passwd", "system-file"],
  ];
  test.each(positives)("%s -> %s", (path, expected) => expect(id(path)).toBe(expected));
  test("traversal, encodings and case", () => {
    for (const p of ["/a/../b", "/a/%2e%2e/b", "/a/%252e%252e/b", "/a/..%5cb", "/x%00.png"]) expect(id(p)).toBe("traversal");
    expect(id("/%2eenv")).toBe("dotenv");
    expect(id("/WP-Login.PHP")).toBe("php");
    expect(id("/.well-known/../etc/passwd")).toBe("traversal");
    expect(id("/.well-known/wp-login.php")).toBeNull();
    expect(id("/%zz/.env")).toBe("dotenv");
    expect(matchSevereSignature("not a url")).toBeNull();
    expect(normalizePath("/a%2fb")).toBe("/a/b");
  });
  const clean = [
    "/", "/catalog", "/pricing", "/status", "/docs", "/docs/api", "/docs/errors", "/docs/errors/security.banned", "/blog", "/blog/key-visual",
    "/legal/terms", "/app", "/app/keys", "/app/logs/req_01", "/app/feedback?t=fbk_1", "/account/security", "/signin?next=%2Fapp",
    "/auth/callback?token=x", "/auth/social/google", "/oauth/authorize?client_id=x", "/pay/abc.def", "/mock/checkout/ord_1",
    "/robots.txt", "/sitemap.xml", "/manifest.webmanifest", "/favicon.ico", "/brand/snapfzz-api.svg", "/opengraph-image", "/environment",
  ];
  test.each(clean)("%s is clean", (path) => expect(id(path)).toBeNull());
  test("every API docs page is clean", () => {
    const apis = (catalog as { apis: { id: string }[] }).apis;
    expect(apis.length).toBeGreaterThan(50);
    for (const api of apis) expect(id(`/docs/api/${api.id}`)).toBeNull();
  });
});

describe("fingerprint", () => {
  test("matches the Rust golden for the same request", async () => {
    const cf = { tlsVersion: "TLSv1.3", tlsCipher: "AEAD-AES128-GCM-SHA256", tlsClientCiphersSha1: "abc", tlsClientExtensionsSha1: "def", tlsClientHelloLength: "512", httpProtocol: "HTTP/2" };
    const f = await fingerprint(new Headers({ "user-agent": "curl/8.4.0", accept: "*/*" }), cf);
    expect(f.fp).toBe("1af341e7421008fdba95ee9e72976ffd");
    expect(f.browserLike).toBe(false);
  });
  test("browser-like needs Mozilla, fetch metadata and no tool", () => {
    expect(isBrowserLike(new Headers(BROWSER))).toBe(true);
    expect(isBrowserLike(new Headers({ "user-agent": "curl/8" }))).toBe(false);
    expect(isBrowserLike(new Headers({ "user-agent": "Mozilla/5.0" }))).toBe(false);
  });
});

describe("decision table", () => {
  test("clean request passes with no event", async () => expect(await run(req("/pricing", BROWSER))).toEqual({ action: "pass" }));
  test("severe, hard ban off: 404 + event that the ingest accepts", async () => {
    const v = await run(req("/.env", BROWSER));
    expect(v.action).toBe("refuse404");
    expect(v.event).toMatchObject({ v: 1, surface: "web", kind: "severe", status: 404, ip: IP, signature_id: "dotenv", ban_candidate: false, cross_site: false });
    expect(v.event?.id).toMatch(/^sev_[A-Za-z0-9]+$/);
    expect(v.event?.fp).toMatch(/^[0-9a-f]{32}$/);
  });
  test("severe from a tool is a ban candidate, only watched", async () => expect((await run(req("/wp-login.php", { "user-agent": "python-requests/2" }))).event?.ban_candidate).toBe(true));
  test("hard ban on: 403", async () => {
    const v = await run(req("/.git/config"), bans({ hard_ban: true }));
    expect(v.action).toBe("refuse403");
    expect(v.event?.status).toBe(403);
  });
  test("cross-site is never acted on", async () => {
    const v = await run(req("/.env", { "sec-fetch-site": "cross-site", "user-agent": "curl/8" }), bans({ hard_ban: true }));
    expect(v.action).toBe("refuse404");
    expect(v.event).toMatchObject({ cross_site: true, ban_candidate: false });
  });
  test("active bans: address, and fingerprint only for tools; never re-reported", async () => {
    expect(await run(req("/x", BROWSER), bans({ ips: [IP] }))).toEqual({ action: "banned403" });
    expect(await run(req("/.env"), bans({ ips: [IP] }))).toEqual({ action: "banned403" });
    const tool = req("/x", { "user-agent": "curl/8" });
    const fp = (await fingerprint(tool.headers, undefined)).fp;
    expect(await run(tool, bans({ fps: [fp] }))).toEqual({ action: "banned403" });
    const browser = req("/x", BROWSER);
    const bfp = (await fingerprint(browser.headers, undefined)).fp;
    expect((await run(browser, bans({ fps: [bfp] }))).action).toBe("pass");
  });
  test("repeats recorded once per window; auto-watch off records nothing; no address is never recorded", async () => {
    expect((await run(req("/.env"))).event).toBeDefined();
    expect(await run(req("/.env"))).toEqual({ action: "refuse404" });
    expect((await run(req("/.env"), bans(), T0 + 61_000)).event).toBeDefined();
    resetGuardState();
    expect(await run(req("/.env"), bans({ auto_watch: false }))).toEqual({ action: "refuse404" });
    expect(await run(new Request(`${H}/.env`))).toEqual({ action: "refuse404" });
  });
  test("events hold no credentials", async () => {
    const v = await run(req("/.env?token=abc&x=1&k=snapfzz_live_x", { authorization: "Bearer snapfzz_live_x", cookie: "s=1" }));
    const text = JSON.stringify(v.event);
    expect(text).not.toContain("snapfzz_live_x");
    expect(text).not.toContain("s=1");
    expect(redactedPath(`${H}/x?code=1&next=/app`)).toBe("/x?code=[redacted]&next=/app");
  });
});

describe("snapshot and guardRequest", () => {
  const list = JSON.stringify({ v: 1, ips: [IP], fps: [], emails: ["h"], settings: { hard_ban: false } });
  test("parses the Worker's snapshot and fills defaults", () => {
    expect(parseBanList(list)).toEqual({ ips: [IP], fps: [], settings: DEFAULT_SETTINGS });
    expect(parseBanList(null).ips).toEqual([]);
    expect(() => parseBanList('{"ips":[1]}')).toThrow();
  });
  test("warm snapshot: no store call per request, stale refresh in the background, failures keep the last copy", async () => {
    let calls = 0;
    let fail = false;
    let now = 0;
    const s = createSnapshot(async () => {
      calls += 1;
      if (fail) throw new Error("kv");
      return list;
    }, () => now);
    expect((await s.ensure()).hasIp(IP)).toBe(true);
    for (let i = 0; i < 10; i += 1) await s.ensure();
    expect(calls).toBe(1);
    fail = true;
    now = SNAPSHOT_TTL_MS;
    const pending: Promise<unknown>[] = [];
    expect((await s.ensure((p) => pending.push(p))).hasIp(IP)).toBe(true);
    await Promise.all(pending);
    expect(calls).toBe(2);
    expect((await s.ensure()).hasIp(IP)).toBe(true);
  });
  test("store down or missing: clean traffic passes, severe is refused, nothing throws", async () => {
    const env: SecurityBindings = { KEYS: { get: async () => { throw new Error("down"); } } };
    expect(await guardRequest(req("/pricing"), { env, cf: undefined, waitUntil: () => undefined })).toBeNull();
    const res = await guardRequest(req("/xmlrpc.php"), { env: {}, cf: undefined, waitUntil: () => undefined });
    expect(res?.status).toBe(404);
    expect(res?.headers.get("x-frame-options")).toBe("DENY");
    expect(res?.headers.get("cache-control")).toBe("no-store");
  });
  test("the report is signed like snapfzz_shared_core::internal::sign", async () => {
    expect(await signInternal("secret", 1_700_000_000_000, "POST", "/internal/security/events", "", '{"events":[]}')).toBe(
      "1700000000000.2b17c0eab89b8b0945c4f4dcb967d130ca62967cd413d3fa1c271d5ef80f5bea",
    );
    const seen: { url: string; init?: RequestInit }[] = [];
    const env: SecurityBindings = { SECURITY: { fetch: async (url, init) => (seen.push({ url, init }), new Response("{}")) }, SECURITY_INGEST_SECRET: "s" };
    await report(env, [{ id: "sev_1" } as SecurityEvent]);
    expect(seen[0]?.url).toBe("https://security.internal/internal/security/events");
    expect(new Headers(seen[0]?.init?.headers).get("X-Snapfzz-Internal")).toMatch(/^\d+\.[0-9a-f]{64}$/);
    await report({}, [{ id: "sev_1" } as SecurityEvent]);
  });
});
