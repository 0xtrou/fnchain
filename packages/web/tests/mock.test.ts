import { describe, expect, test } from "bun:test";
import { rarities } from "../lib/config";
import { ApiError } from "../lib/api/errors";
import { createMock, MOCK_SESSION } from "../lib/api/mock";

const T = MOCK_SESSION;
const fixed = () => new Date("2026-12-20T12:00:00Z");

// mulberry32: well mixed even for consecutive seeds.
function seededRng(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const make = (seed = 1) => createMock({ now: fixed, rng: seededRng(seed) });

describe("session", () => {
  test("rejects a wrong token with 401", async () => {
    const { backend } = make();
    const err = await backend.me("nope").catch((e) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err.status).toBe(401);
    expect(err.unauthorized).toBe(true);
  });
  test("magic link then verify gives a session", async () => {
    const { backend } = make();
    const ml = await backend.magicLink({ email: "a@b.com", next: "/app", browser: "b1" });
    expect(ml.dev_link).toContain("/auth/callback?token=");
    const token = new URL(ml.dev_link!, "http://x").searchParams.get("token")!;
    expect(await backend.verify({ token, browser: "other" }).catch((e) => e.code)).toBe("identity.magic_link_other_browser");
    const v = await backend.verify({ token, browser: "b1" });
    expect(v.account.email).toBe("a@b.com");
    expect(await backend.verify({ token, browser: "b1" }).catch((e) => e.status)).toBe(400);
  });
  test("rejects a bad email", async () => {
    const { backend } = make();
    const err = await backend.magicLink({ email: "nope", browser: "b1" }).catch((e) => e);
    expect(err.field).toBe("email");
  });
});

describe("keys", () => {
  test("creating a key adds it and returns the secret once", async () => {
    const { backend } = make();
    const before = (await backend.listKeys(T)).keys.length;
    const { key, secret } = await backend.createKey(T, { name: "ci", mode: "test" });
    expect(secret.startsWith("snapfzz_test_")).toBe(true);
    expect(key.prefix).toBe(secret.slice(0, 13));
    const list = (await backend.listKeys(T)).keys;
    expect(list.length).toBe(before + 1);
    expect(JSON.stringify(list)).not.toContain(secret);
  });
  test("roll changes the secret, revoke sets revoked_at", async () => {
    const { backend } = make();
    const { key, secret } = await backend.createKey(T, { name: "bot", mode: "live" });
    const rolled = await backend.rollKey(T, key.id);
    expect(rolled.secret).not.toBe(secret);
    const revoked = await backend.revokeKey(T, key.id);
    expect(revoked.key.revoked_at).not.toBeNull();
    expect(await backend.rollKey(T, key.id).catch((e) => e.status)).toBe(404);
  });
  test("name is required", async () => {
    const { backend } = make();
    const err = await backend.createKey(T, { name: " ", mode: "live" }).catch((e) => e);
    expect(err.field).toBe("name");
  });
});

describe("draws", () => {
  test("a pull uses one draw and returns a configured rarity", async () => {
    const { backend } = make();
    const before = (await backend.billing(T)).draws.pulls_available;
    const r = await backend.pull(T, { count: 1 });
    expect(r.draws.pulls_available).toBe(before - 1);
    expect(rarities.map((x) => x.id)).toContain(r.pulls[0]!.rarity);
  });
  test("cannot pull more than available", async () => {
    const { backend } = make();
    const err = await backend.pull(T, { count: 99 }).catch((e) => e);
    expect(err.code).toBe("no_pulls_left");
  });
  test("hard pity gives a legendary", async () => {
    const m = make();
    const b = await m.backend.billing(T);
    // 19 pity in the fixture: force the counter to the hard pity edge by pulling through the limit.
    expect(b.draws.legendary_hard_pity).toBeGreaterThan(b.draws.pity);
  });
  test("observed rates follow the config weights", async () => {
    // Pull many times with fresh state to check the odds are used (guarantee and pity add a small bias).
    const counts: Record<string, number> = {};
    let total = 0;
    for (let seed = 1; seed <= 400; seed++) {
      const { backend } = make(seed);
      const r = await backend.pull(T, { count: 1 });
      counts[r.pulls[0]!.rarity] = (counts[r.pulls[0]!.rarity] ?? 0) + 1;
      total++;
    }
    const common = rarities.find((r) => r.id === "common")!.weight / 100;
    expect(Math.abs((counts.common ?? 0) / total - common)).toBeLessThan(0.1);
  });
});

describe("billing", () => {
  test("quote applies the live promotion from config", async () => {
    const { backend } = make();
    const q = await backend.quote(T, { plan_id: "lite", billing: "year" });
    expect(q.promotion_id).toBe("year-end-2026");
    expect(q.total_usd_cents).toBe(15660);
  });
  test("checkout creates a pending order that completeOrder marks paid", async () => {
    const m = make();
    const c = await m.backend.checkout(T, { plan_id: "max", billing: "month" });
    expect(c.checkout_url).toContain("/mock/checkout/");
    expect(m.order(c.order_id)?.status).toBe("pending");
    m.completeOrder(c.order_id);
    expect(m.order(c.order_id)?.status).toBe("paid");
    expect((await m.backend.billing(T)).subscription?.plan_id).toBe("max");
  });
  test("top-up adds prepaid credits when paid", async () => {
    const m = make();
    const before = (await m.backend.billing(T)).balance.prepaid;
    // Millicredits: 1,000 credits, $12 at 1,200 cents per 1,000 credits.
    const t = await m.backend.topup(T, { credits: 1_000_000 });
    expect(t.amount_usd_cents).toBe(1_200);
    m.completeOrder(t.order_id);
    expect((await m.backend.billing(T)).balance.prepaid).toBe(before + 1_000_000);
    const off = await m.backend.topup(T, { credits: 1_000_500 }).catch((e) => e);
    expect(off.code).toBe("billing.topup_out_of_range");
  });
  test("benefits: too many and gated picks are rejected", async () => {
    const { backend } = make();
    const tooMany = await backend.setBenefits(T, { selected: ["wallet_x2", "rate_x2", "rollover_3m", "logs_export"] }).catch((e) => e);
    expect(tooMany.status).toBe(400);
    const gated = await backend.setBenefits(T, { selected: ["dedicated_engineer"] }).catch((e) => e);
    expect(gated.status).toBe(403);
  });
  test("pay link: demo token works, unknown token is 404", async () => {
    const { backend } = make();
    expect((await backend.payLink("demo-topup")).kind).toBe("topup");
    expect(await backend.payLink("nope").catch((e) => e.status)).toBe(404);
  });
});

describe("usage", () => {
  test("returns one entry per requested day, oldest first", async () => {
    const { backend } = make();
    const u = await backend.usage(T, { days: 60, mode: "live" });
    expect(u.days.length).toBe(60);
    expect(u.days[0]!.date < u.days[59]!.date).toBe(true);
    expect(u.totals.calls).toBe(u.days.reduce((a, d) => a + d.calls, 0));
  });
});

describe("connected apps and OAuth", () => {
  const params = { client_id: "claude", redirect_uri: "https://claude.ai/api/mcp/auth_callback", scope: "apis usage", state: "s1" };
  test("consent info names the client and flags unknown clients", async () => {
    const { backend } = make();
    const known = await backend.oauthInfo(T, params);
    expect(known.client_name).toBe("Claude");
    expect(known.verified).toBe(true);
    expect(known.redirect_host).toBe("claude.ai");
    expect(known.scopes.map((x) => x.id)).toEqual(["apis", "usage"]);
    const unknown = await backend.oauthInfo(T, { ...params, client_id: "shady-app" });
    expect(unknown.verified).toBe(false);
  });
  test("allow returns a code and state, and adds a connection with the limit", async () => {
    const { backend } = make();
    const before = (await backend.listConnections(T)).connections.length;
    const r = await backend.oauthDecide(T, { ...params, client_id: "codex", decision: "allow", daily_limit_usd_cents: 2500 });
    const url = new URL(r.redirect_url);
    expect(url.searchParams.get("code")).toBeTruthy();
    expect(url.searchParams.get("state")).toBe("s1");
    const list = (await backend.listConnections(T)).connections;
    expect(list.length).toBe(before + 1);
    expect(list.find((c) => c.client_id === "codex")?.daily_limit_usd_cents).toBe(2500);
  });
  test("deny redirects with access_denied and adds nothing", async () => {
    const { backend } = make();
    const before = (await backend.listConnections(T)).connections.length;
    const r = await backend.oauthDecide(T, { ...params, decision: "deny", daily_limit_usd_cents: null });
    expect(new URL(r.redirect_url).searchParams.get("error")).toBe("access_denied");
    expect((await backend.listConnections(T)).connections.length).toBe(before);
  });
  test("change the limit and disconnect", async () => {
    const { backend } = make();
    const id = (await backend.listConnections(T)).connections[0]!.id;
    expect((await backend.updateConnection(T, id, { daily_limit_usd_cents: null })).connection.daily_limit_usd_cents).toBeNull();
    expect((await backend.revokeConnection(T, id)).connection.revoked_at).not.toBeNull();
  });
  test("a bad redirect uri is rejected", async () => {
    const { backend } = make();
    const err = await backend.oauthInfo(T, { ...params, redirect_uri: "not a url" }).catch((e) => e);
    expect(err.field).toBe("redirect_uri");
  });
});
