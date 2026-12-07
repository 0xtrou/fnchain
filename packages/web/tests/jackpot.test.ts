import { describe, expect, test } from "bun:test";
import { jackpot, rarities } from "../lib/config";
import { jackpotSpinMc, jackpotStatusMc } from "../lib/api/jackpot-wire";
import { allowance, createJackpotMock, rollPrize } from "../lib/api/mock-jackpot";
import { ago, countdown, creditsText, fanOrder, noFreeSpins, potPercent } from "../lib/jackpot";
import { fxOf } from "../lib/rarity-fx";
import { clientIpSig } from "../lib/api/client-ip";

const H = 3_600_000;
const DAY = 86_400_000;
const T = 20_000 * DAY + 10 * H;

describe("jackpot config (DEC-070)", () => {
  test("two pots of 50,000 credits, prizes weigh 100", () => {
    expect(jackpot.pots.map((p) => [p.id, p.channel, p.credits])).toEqual([["human", "web", 50_000], ["agent", "cli", 50_000]]);
    expect(jackpot.prizes.reduce((s, p) => s + p.weight, 0)).toBe(100);
    expect(jackpot.prizes.reduce((s, p) => s + p.credits * p.weight, 0) / 100).toBe(125);
  });
  test("a roll maps to prizes by weight", () => {
    expect(rollPrize(0).credits).toBe(50_000);
    expect(rollPrize(0.5).credits).toBe(100_000);
    expect(rollPrize(0.99).credits).toBe(1_000_000);
  });
});

describe("jackpot limits", () => {
  test("two spins a UTC day, two hours apart", () => {
    expect(allowance([], T)).toEqual({ spins_left_today: 2, next_spin_at: null });
    expect(allowance([T - H], T)).toEqual({ spins_left_today: 1, next_spin_at: T + H });
    expect(allowance([T - 5 * H, T - 3 * H], T)).toEqual({ spins_left_today: 0, next_spin_at: 20_001 * DAY });
  });
});

describe("jackpot mock", () => {
  const make = (mode?: string) => {
    let now = T;
    let bonus = 0;
    const m = createJackpotMock(() => new Date(now), (t) => { if (t !== "ok") throw new Error("401"); }, (mc) => { bonus += mc; }, () => 0.1, mode);
    return { m, bonus: () => bonus, tick: (ms: number) => { now += ms; } };
  };
  test("signed out sees the pots, not limits", async () => {
    const { m } = make();
    const s = await m.jackpot(null);
    expect(s.you).toBeNull();
    expect(s.pots).toHaveLength(2);
  });
  test("a spin credits the bonus, then the cooldown applies", async () => {
    const { m, bonus, tick } = make();
    const r = await m.jackpotSpin("ok");
    expect(r.spin.credits).toBe(50_000);
    expect(Date.parse(r.spin.expires_at) - Date.parse(r.spin.created_at)).toBe(jackpot.credit_expiry_hours * H);
    expect(bonus()).toBe(50_000);
    await expect(m.jackpotSpin("ok")).rejects.toMatchObject({ code: "jackpot.cooldown" });
    tick(2 * H);
    await m.jackpotSpin("ok");
    await expect(m.jackpotSpin("ok")).rejects.toMatchObject({ code: "jackpot.daily_limit" });
    expect((await m.jackpot("ok")).you?.wins).toHaveLength(2);
  });
  test("an empty pot refuses and costs nothing", async () => {
    const { m, bonus } = make("empty");
    expect((await m.jackpot("ok")).pots.find((p) => p.id === "human")?.empty).toBe(true);
    await expect(m.jackpotSpin("ok")).rejects.toMatchObject({ code: "jackpot.pot_empty" });
    expect(bonus()).toBe(0);
    expect((await m.jackpot("ok")).you?.spins_left_today).toBe(2);
  });
});

describe("forwarded visitor address", () => {
  test("signed like billing checks it (same vector as snapfzz-billing-core)", async () => {
    expect(await clientIpSig("s3cret", "203.0.113.7", 1_700_000_000_000)).toBe("1700000000000.a70431bc64a47f9fc1e2de42999414b26c28a6a9cc5a927c1968df3c0bfc9512");
  });
});

describe("jackpot display", () => {
  test("countdowns and percentages", () => {
    expect(countdown(4 * H)).toBe("4:00:00");
    expect(countdown(65_000)).toBe("1:05");
    expect(countdown(-5)).toBe("0:00");
    expect(potPercent(0, 100)).toBe(0);
    expect(potPercent(1, 100_000)).toBe(1);
    expect(potPercent(50, 100)).toBe(50);
    expect(creditsText(250_000)).toBe("250 credits");
    expect(ago(new Date(T - 5 * 60_000).toISOString(), T)).toBe("5 min ago");
  });
  test("an account without free grants gets one plain line (DEC-072)", () => {
    expect(noFreeSpins("disposable_email")).toBe("Free spins need a permanent email address.");
    expect(noFreeSpins("same_mailbox")).toBe("This mailbox spins in its first account.");
    expect(noFreeSpins(null)).toBe("Free spins need a permanent email address.");
  });
  test("wire amounts become millicredits", () => {
    const s = jackpotStatusMc({
      id: "j", name: "Free jackpot", open: true, starts_at: "", ends_at: null, daily_spins: 2, cooldown_minutes: 120, credit_expiry_hours: 4,
      total: { total: "100000", remaining: "99750" },
      pots: [{ id: "human", name: "Humans", channel: "web", total: "50000", remaining: "49750", empty: false }],
      prizes: [{ credits: "50", weight: 50, rarity: "common" }],
      recent: [{ winner: "a•••@g•••", credits: "250", pot: "human", created_at: "" }],
      you: { channel: "web", pot: "human", email_verified: true, spins_left_today: 1, next_spin_at: null, wins: [{ id: "s", pot: "human", prize: "250", credits: "250", created_at: "", expires_at: "" }] },
    });
    expect(s.pots[0]!.remaining).toBe(49_750_000);
    expect(s.you?.wins[0]!.credits).toBe(250_000);
    const r = jackpotSpinMc({ spin: { id: "s", pot: "human", channel: "web", prize: "250", credits: "120", rarity: "epic", created_at: "", expires_at: "", pot_remaining: "0" }, you: { spins_left_today: 1, next_spin_at: null }, replayed: false });
    expect([r.spin.prize, r.spin.credits, r.spin.pot_remaining]).toEqual([250_000, 120_000, 0]);
  });
});

describe("jackpot page layout", () => {
  test("the fan puts the biggest prize in the centre, smaller ones on both sides", () => {
    const fan = fanOrder(jackpot.prizes.map((p) => ({ credits: p.credits })));
    expect(fan.map((p) => p.credits)).toEqual([50, 100, 1000, 250, 500]);
    expect(fanOrder([])).toEqual([]);
    expect(fanOrder([{ credits: 5 }]).map((p) => p.credits)).toEqual([5]);
  });
  test("every prize rarity is a Draws rarity, so the cards get its colour and motion", () => {
    const ids = rarities.map((r) => r.id);
    for (const p of jackpot.prizes) expect(ids).toContain(p.rarity);
  });
  test("card motion family by rarity id, or by rank for other ids", () => {
    const tone = (id: string, rank: number) => ({ id, name: id, color: "#888", rank });
    expect(fxOf(tone("legendary", 3))).toBe("legendary");
    expect(fxOf(tone("gold", 3))).toBe("legendary");
    expect(fxOf(tone("silver", 1))).toBe("rare");
    expect(fxOf(tone("b", 1), 5)).toBe("uncommon");
  });
});
