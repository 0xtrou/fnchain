// `fnchain auth login` with the device grant (RFC 8628, ADR-038), run in-process against a fake server.
import { describe, expect, test } from "bun:test";
import { decode } from "../src/auth/tokens";
import { ACCOUNT, HOST, type Seen, cli, json, memoryStore, server, signedIn, tokens } from "./helpers";

const START = { device_code: "sdc_device1", user_code: "BCDF-GHJK", verification_uri: "http://127.0.0.1:3000/device", verification_uri_complete: "http://127.0.0.1:3000/device?code=BCDF-GHJK", expires_in: 900, interval: 5 };
const TOKENS = { access_token: "fnchaino_new", token_type: "Bearer", expires_in: 3600, refresh_token: "fnchainr_new", scope: "apis usage console" };
const oauthError = (code: string, error: string) => json({ error, error_description: error, code }, 400);
const ME = { account: { id: "acc_1", email: "dev@mail.localhost", name: null, created_at: "2026-12-01T00:00:00Z" }, auth: { via: "cli", scopes: ["apis", "usage", "console"] } };
const form = (s: Seen) => new URLSearchParams(s.body ?? "");

/** A token endpoint that answers with the given replies in order, then tokens. */
function stack(replies: Response[], extra: Record<string, (s: Seen) => Response> = {}) {
  let n = 0;
  return server({
    [`POST ${HOST.auth}/oauth/device_authorization`]: () => json(START),
    [`POST ${HOST.auth}/oauth/token`]: () => replies[n++] ?? json(TOKENS),
    [`GET ${HOST.auth}/v1/me`]: () => json(ME),
    ...extra,
  });
}

describe("auth login with a one-time code", () => {
  test("shows the code, waits while pending, slows down when asked, and keeps the tokens", async () => {
    const srv = stack([oauthError("identity.oauth_authorization_pending", "authorization_pending"), oauthError("identity.oauth_slow_down", "slow_down")]);
    const store = memoryStore();
    const waits: number[] = [];
    const r = await cli(["auth", "login"], { fetch: srv.fetch, store: () => store, sleep: async (ms) => void waits.push(ms) });
    expect(r.code).toBe(0);
    expect(r.err).toContain("BCDF-GHJK");
    expect(r.err).toContain("http://127.0.0.1:3000/device");
    expect(r.out).toContain("dev@mail.localhost");
    // 5 s, 5 s, then 10 s after slow_down.
    expect(waits).toEqual([5000, 5000, 10000]);
    const start = srv.seen.find((s) => s.url.pathname === "/oauth/device_authorization");
    expect(form(start as Seen).get("client_id")).toBe("fnchain-cli");
    expect(form(start as Seen).get("scope")).toBe("apis usage console");
    const polls = srv.seen.filter((s) => s.url.pathname === "/oauth/token").map(form);
    expect(polls.every((p) => p.get("grant_type") === "urn:ietf:params:oauth:grant-type:device_code" && p.get("device_code") === "sdc_device1")).toBe(true);
    expect(decode(store.data[ACCOUNT] ?? "")?.access).toBe("fnchaino_new");
  });

  test("opens the page with the code filled in only when asked and interactive", async () => {
    const opened: string[] = [];
    const r = await cli(["auth", "login"], { fetch: stack([]).fetch, isTTY: true, env: { FNCHAIN_NO_BROWSER: "" }, open: (u) => (opened.push(u), true) });
    expect(r.code).toBe(0);
    expect(opened).toEqual([START.verification_uri_complete]);
    const quiet: string[] = [];
    await cli(["auth", "login", "--no-browser"], { fetch: stack([]).fetch, isTTY: true, env: { FNCHAIN_NO_BROWSER: "" }, open: (u) => (quiet.push(u), true) });
    expect(quiet).toEqual([]);
  });

  test("a denied code exits 3 and keeps nothing", async () => {
    const store = memoryStore();
    const r = await cli(["auth", "login"], { fetch: stack([oauthError("identity.oauth_access_denied", "access_denied")]).fetch, store: () => store });
    expect(r.code).toBe(3);
    expect(r.err).toContain("declined");
    expect(store.data[ACCOUNT]).toBeUndefined();
  });

  test("an expired code says to start again", async () => {
    const r = await cli(["auth", "login", "--json"], { fetch: stack([oauthError("identity.oauth_expired_token", "expired_token")]).fetch });
    expect(r.code).toBe(3);
    expect(JSON.parse(r.out).error.code).toBe("cli.device_expired");
  });

  test("a second login revokes the first sign-in", async () => {
    const revoked: string[] = [];
    const srv = stack([], { [`POST ${HOST.auth}/oauth/revoke`]: (s) => (revoked.push(form(s).get("token") ?? ""), json({})) });
    const r = await cli(["auth", "login"], { fetch: srv.fetch, store: () => signedIn(tokens({ refresh: "fnchainr_old" })) });
    expect(r.code).toBe(0);
    expect(revoked).toEqual(["fnchainr_old"]);
  });
});
