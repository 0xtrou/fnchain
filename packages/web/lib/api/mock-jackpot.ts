// FNCHAIN_MOCK=1: the free jackpot (DEC-070) with the service's rules, from packages/pricing/jackpot.json:
// prizes by weight, a pot gives what is left, two spins per UTC day and two hours between them,
// credits expire after the configured hours. The website always spins the human pot.
// FNCHAIN_MOCK_JACKPOT=empty starts with the human pot empty; =cooldown starts just after a win.
// FNCHAIN_MOCK_JACKPOT_ROLL=0.99 fixes the roll in [0, 1), to review the reveal of one prize.
import { jackpot } from "../config";
import { toMc } from "../credits";
import { ApiError } from "./errors";
import type { Backend, JackpotMyWin, JackpotStatus, JackpotWin } from "./types";

const DAY = 86_400_000;
const MIN = 60_000;

/** The prize for a roll in [0, 1), by weight, like `Jackpot::roll`. */
export function rollPrize(r: number): { credits: number; rarity: string } {
  const total = jackpot.prizes.reduce((s, p) => s + p.weight, 0);
  let x = Math.floor(r * total);
  for (const p of jackpot.prizes) {
    if (x < p.weight) return { credits: toMc(p.credits), rarity: p.rarity };
    x -= p.weight;
  }
  const last = jackpot.prizes[jackpot.prizes.length - 1]!;
  return { credits: toMc(last.credits), rarity: last.rarity };
}

/** When the next spin is allowed after spins at `times` (ms), like `Jackpot::allowance`. */
export function allowance(times: number[], now: number): { spins_left_today: number; next_spin_at: number | null } {
  const today = Math.floor(now / DAY);
  const used = times.filter((t) => Math.floor(t / DAY) === today).length;
  const left = Math.max(0, jackpot.daily_spins - used);
  const cooldownUntil = times.length ? Math.max(...times) + jackpot.cooldown_minutes * MIN : null;
  if (left === 0) return { spins_left_today: 0, next_spin_at: Math.max((today + 1) * DAY, cooldownUntil ?? 0) };
  return { spins_left_today: left, next_spin_at: cooldownUntil !== null && cooldownUntil > now ? cooldownUntil : null };
}

const SEED_WINNERS = ["m•••@g•••", "k•••@p•••", "d•••@o•••", "s•••@g•••", "j•••@h•••", "r•••@f•••", "t•••@g•••", "a•••@i•••"];

export function createJackpotMock(
  clock: () => Date,
  authed: (token: string) => void,
  credit: (mc: number) => void,
  rng: () => number,
  mode = process.env.FNCHAIN_MOCK_JACKPOT,
): Pick<Backend, "jackpot" | "jackpotSpin"> {
  const t0 = clock().getTime();
  const remaining: Record<string, number> = Object.fromEntries(jackpot.pots.map((p) => [p.id, toMc(p.credits)]));
  const recent: JackpotWin[] = [];
  SEED_WINNERS.forEach((winner, i) => {
    const pot = jackpot.pots[i % jackpot.pots.length]!.id;
    const credits = toMc(jackpot.prizes[(i * 3) % 4]!.credits);
    remaining[pot] = (remaining[pot] ?? 0) - credits * 9;
    recent.push({ winner, credits, pot, created_at: new Date(t0 - (i * 23 + 4) * MIN).toISOString() });
  });
  if (mode === "empty") remaining.human = 0;
  const mine: (JackpotMyWin & { at: number })[] = [];
  if (mode === "cooldown") {
    const at = t0 - 25 * MIN;
    mine.push({ id: "spin_seed", pot: "human", prize: toMc(100), credits: toMc(100), created_at: new Date(at).toISOString(), expires_at: new Date(at + jackpot.credit_expiry_hours * 3_600_000).toISOString(), at });
  }
  let seq = 0;

  const status = (signedIn: boolean): JackpotStatus => {
    const now = clock().getTime();
    const pots = jackpot.pots.map((p) => {
      const total = toMc(p.credits);
      const left = Math.max(0, remaining[p.id] ?? total);
      return { id: p.id, name: p.name, channel: p.channel, total, remaining: left, empty: left <= 0 };
    });
    const sum = (k: "total" | "remaining") => pots.reduce((s, p) => s + p[k], 0);
    const a = allowance(mine.map((m) => m.at), now);
    return {
      id: jackpot.id,
      name: jackpot.name,
      open: now >= Date.parse(jackpot.starts_at) && (jackpot.ends_at === null || now < Date.parse(jackpot.ends_at)),
      starts_at: jackpot.starts_at,
      ends_at: jackpot.ends_at,
      daily_spins: jackpot.daily_spins,
      cooldown_minutes: jackpot.cooldown_minutes,
      credit_expiry_hours: jackpot.credit_expiry_hours,
      total: { total: sum("total"), remaining: sum("remaining") },
      pots,
      prizes: jackpot.prizes.map((p) => ({ credits: toMc(p.credits), weight: p.weight, rarity: p.rarity })),
      recent: structuredClone(recent.slice(0, jackpot.recent_wins)),
      you: signedIn
        ? {
            channel: "web",
            pot: "human",
            email_verified: true,
            free_grants: true,
            free_grants_block: null,
            spins_left_today: a.spins_left_today,
            next_spin_at: a.next_spin_at === null ? null : new Date(a.next_spin_at).toISOString(),
            wins: mine.filter((m) => Date.parse(m.expires_at) > now).map(({ at: _at, ...w }) => w),
          }
        : null,
    };
  };

  return {
    async jackpot(token) {
      if (!token) return status(false);
      try {
        authed(token);
        return status(true);
      } catch {
        return status(false);
      }
    },
    async jackpotSpin(token) {
      authed(token);
      const now = clock().getTime();
      const a = allowance(mine.map((m) => m.at), now);
      if (a.next_spin_at !== null) {
        const daily = a.spins_left_today === 0;
        throw new ApiError(429, {
          type: "rate_limited",
          code: daily ? "jackpot.daily_limit" : "jackpot.cooldown",
          message: daily ? `No spins left today. Your next spin is at ${new Date(a.next_spin_at).toISOString()}.` : `Your next spin is at ${new Date(a.next_spin_at).toISOString()}.`,
          retryable: true,
        });
      }
      const left = remaining.human ?? 0;
      if (left <= 0) throw new ApiError(410, { type: "gone", code: "jackpot.pot_empty", message: "This pot is empty. Every credit in it has been won." });
      const fixed = Number(process.env.FNCHAIN_MOCK_JACKPOT_ROLL ?? "");
      const prize = rollPrize(process.env.FNCHAIN_MOCK_JACKPOT_ROLL && fixed >= 0 && fixed < 1 ? fixed : rng());
      const credits = Math.min(prize.credits, left);
      remaining.human = left - credits;
      credit(credits);
      const id = `spin_${(++seq).toString(36)}`;
      const expires = now + jackpot.credit_expiry_hours * 3_600_000;
      const created_at = new Date(now).toISOString();
      mine.unshift({ id, pot: "human", prize: prize.credits, credits, created_at, expires_at: new Date(expires).toISOString(), at: now });
      recent.unshift({ winner: "y•••@s•••", credits, pot: "human", created_at });
      const after = allowance(mine.map((m) => m.at), now);
      return {
        spin: { id, pot: "human", channel: "web", prize: prize.credits, credits, rarity: prize.rarity, created_at, expires_at: new Date(expires).toISOString(), pot_remaining: remaining.human },
        you: { spins_left_today: after.spins_left_today, next_spin_at: after.next_spin_at === null ? null : new Date(after.next_spin_at).toISOString() },
        replayed: false,
      };
    },
  };
}
