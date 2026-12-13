// fnchain jackpot and fnchain jackpot spin against a fake billing Worker (DEC-070).
import { describe, expect, test } from "bun:test";
import { KeychainError } from "../src/auth/keychain";
import { inTime } from "../src/commands/jackpot";
import { EXIT } from "../src/errors";
import { HOST, apiError, cli, json, server, signedIn } from "./helpers";

const IN_2H = new Date(Date.now() + 2 * 3_600_000 + 30_000).toISOString();
const IN_4H = new Date(Date.now() + 4 * 3_600_000).toISOString();

const status = (you: unknown = null) => ({
  id: "free-jackpot-2026", name: "Free jackpot", open: true, starts_at: "2026-12-06T00:00:00Z", ends_at: null,
  daily_spins: 2, cooldown_minutes: 120, credit_expiry_hours: 4,
  total: { total: "100000", remaining: "84000" },
  pots: [
    { id: "human", name: "Humans", channel: "web", total: "50000", remaining: "44600", empty: false },
    { id: "agent", name: "Agents", channel: "cli", total: "50000", remaining: "0", empty: true },
  ],
  prizes: [{ credits: "50", weight: 50, rarity: "common" }, { credits: "1000", weight: 1, rarity: "legendary" }],
  recent: [],
  you,
});
const you = { channel: "cli", pot: "agent", email_verified: true, spins_left_today: 1, next_spin_at: IN_2H, wins: [{ id: "spin_1", pot: "agent", prize: "250", credits: "250", created_at: new Date().toISOString(), expires_at: IN_4H }] };
const won = (over: Record<string, unknown> = {}) => ({
  spin: { id: "spin_2", pot: "agent", channel: "cli", prize: "250", credits: "250", rarity: "epic", created_at: new Date().toISOString(), expires_at: "2026-12-06T22:31:00Z", pot_remaining: "39000", ...over },
  you: { spins_left_today: 1, next_spin_at: "2026-12-06T20:31:00Z" },
  replayed: false,
});

describe("jackpot", () => {
  test("signed out: the pots, and how to sign in", async () => {
    const s = server({ [`GET ${HOST.billing}/v1/jackpot`]: () => json(status()) });
    const r = await cli(["jackpot"], { fetch: s.fetch });
    expect(r.code).toBe(EXIT.ok);
    expect(r.out).toContain("Humans");
    expect(r.out).toContain("44,600 of 50,000 left");
    expect(r.out).toContain("empty");
    expect(r.out).toContain("fnchain auth login");
    expect(s.seen[0]!.headers.get("Authorization")).toBeNull();
  });

  test("headless host without a credential store still shows the public pots", async () => {
    const s = server({ [`GET ${HOST.billing}/v1/jackpot`]: () => json(status()) });
    const broken = {
      name: "Secret Service",
      get: () => {
        throw new KeychainError("secret-tool is not installed.");
      },
      set: () => {},
      delete: () => false,
    };
    const r = await cli(["jackpot"], { fetch: s.fetch, store: () => broken });
    expect(r.code).toBe(EXIT.ok);
    expect(r.out).toContain("Humans");
    expect(r.out).toContain("44,600 of 50,000 left");
    expect(s.seen[0]!.headers.get("Authorization")).toBeNull();
  });

  test("signed in: your pot, spins and credits", async () => {
    const s = server({ [`GET ${HOST.billing}/v1/jackpot`]: () => json(status(you)) });
    const r = await cli(["jackpot"], { fetch: s.fetch, store: signedIn });
    expect(r.out).toContain("your pot");
    expect(r.out).toContain("1 left today · next spin in 2 h 01 min");
    expect(r.out).toContain("250 expire in");
    expect(s.seen[0]!.headers.get("Authorization")).toBe("Bearer fnchaino_access1");
    expect((await cli(["jackpot", "--quiet"], { fetch: s.fetch, store: signedIn })).out).toBe(IN_2H);
  });

  test("spin prints the prize like draws pull, with one idempotency key", async () => {
    const s = server({ [`POST ${HOST.billing}/v1/jackpot/spin`]: () => json(won()) });
    const r = await cli(["jackpot", "spin"], { fetch: s.fetch, store: signedIn });
    expect(r.code).toBe(EXIT.ok);
    expect(r.out).toContain("epic  250 credits");
    expect(r.out).toContain("until 2026-12-06 22:31 UTC");
    expect(r.out).toContain("1 spin left today. Next spin at 2026-12-06 20:31 UTC.");
    expect(s.seen[0]!.headers.get("Idempotency-Key")).toMatch(/^cli-[0-9a-f-]{36}$/);
  });

  test("a nearly empty pot gives what is left", async () => {
    const s = server({ [`POST ${HOST.billing}/v1/jackpot/spin`]: () => json(won({ credits: "120", rarity: "epic" })) });
    expect((await cli(["jackpot", "spin"], { fetch: s.fetch, store: signedIn })).out).toContain("120 credits (the pot had 120 left)");
  });

  test("--json is the server's answer", async () => {
    const s = server({ [`POST ${HOST.billing}/v1/jackpot/spin`]: () => json(won()) });
    const r = await cli(["jackpot", "spin", "--json"], { fetch: s.fetch, store: signedIn });
    expect(JSON.parse(r.out).spin.credits).toBe("250");
  });

  test("a TTY gets the reel, then the result", async () => {
    const s = server({
      [`GET ${HOST.billing}/v1/jackpot`]: () => json(status(you)),
      [`POST ${HOST.billing}/v1/jackpot/spin`]: () => json(won()),
    });
    let t = 0;
    const r = await cli(["jackpot", "spin"], { fetch: s.fetch, store: signedIn, isTTY: true, sleep: async (ms) => { t += ms; } });
    expect(r.code).toBe(EXIT.ok);
    expect(r.stdout.join("")).toContain("spinning");
    expect(t).toBeGreaterThan(0);
    expect(r.out).toContain("250 credits");
  });

  test("cooldown exits as rate limited with when to come back", async () => {
    const s = server({ [`POST ${HOST.billing}/v1/jackpot/spin`]: () => apiError(429, "jackpot.cooldown", "Your next spin is at 2026-12-06T20:31:00Z.", { type: "rate_limited", next_spin_at: "2026-12-06T20:31:00Z", retry_after_s: 3600 }) });
    const r = await cli(["jackpot", "spin"], { fetch: s.fetch, store: signedIn });
    expect(r.code).toBe(EXIT.rateLimited);
    expect(r.err).toContain("Your next spin is at");
    const j = await cli(["jackpot", "spin", "--json"], { fetch: s.fetch, store: signedIn });
    expect(JSON.parse(j.out).error).toMatchObject({ code: "jackpot.cooldown", next_spin_at: "2026-12-06T20:31:00Z" });
  });

  test("other refusals keep their exit codes", async () => {
    const cases: [number, string, string, number][] = [
      [429, "jackpot.daily_limit", "rate_limited", EXIT.rateLimited],
      [429, "jackpot.ip_limit", "rate_limited", EXIT.rateLimited],
      [403, "jackpot.wrong_channel", "forbidden", EXIT.unauthorized],
      [403, "jackpot.email_not_verified", "forbidden", EXIT.unauthorized],
      [410, "jackpot.pot_empty", "gone", EXIT.other],
    ];
    for (const [status, code, type, exit] of cases) {
      const s = server({ [`POST ${HOST.billing}/v1/jackpot/spin`]: () => apiError(status, code, code, { type }) });
      expect((await cli(["jackpot", "spin"], { fetch: s.fetch, store: signedIn })).code).toBe(exit);
    }
  });

  test("spinning needs a sign-in", async () => {
    expect((await cli(["jackpot", "spin"])).code).toBe(EXIT.unauthorized);
  });

  test("times read as people say them", () => {
    const now = Date.parse("2026-12-06T18:00:00Z");
    expect(inTime(null, now)).toBe("now");
    expect(inTime("2026-12-06T17:00:00Z", now)).toBe("now");
    expect(inTime("2026-12-06T18:12:00Z", now)).toBe("in 12 min");
    expect(inTime("2026-12-06T20:05:00Z", now)).toBe("in 2 h 05 min");
  });
});
