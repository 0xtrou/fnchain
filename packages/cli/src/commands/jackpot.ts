// jackpot | jackpot spin: the free jackpot (DEC-070). Agents spin the agent pot from the CLI signed in with
// `snapfzz auth login`; people spin the human pot on the website. The roll happens on the server; the CLI
// only animates while it waits. Output mirrors `snapfzz draws pull`: the rarity, then the prize in bold.
import { randomUUID } from "node:crypto";
import type { App } from "../app";
import { command } from "../builder";
import { CliError } from "../errors";
import { kv } from "../output";

type Pot = { id: string; name: string; channel: "web" | "cli"; total: string; remaining: string; empty: boolean };
type Prize = { credits: string; weight: number; rarity: string };
type MyWin = { id: string; pot: string; prize: string; credits: string; created_at: string; expires_at: string };
type You = { channel: "web" | "cli"; pot: string | null; email_verified: boolean; spins_left_today: number; next_spin_at: string | null; wins: MyWin[] };
export type Status = {
  name: string;
  open: boolean;
  daily_spins: number;
  cooldown_minutes: number;
  credit_expiry_hours: number;
  total: { total: string; remaining: string };
  pots: Pot[];
  prizes: Prize[];
  recent: { winner: string; credits: string; pot: string; created_at: string }[];
  you: You | null;
};
export type Spin = {
  spin: { id: string; pot: string; channel: string; prize: string; credits: string; rarity: string | null; created_at: string; expires_at: string; pot_remaining: string };
  you: { spins_left_today: number; next_spin_at: string | null };
  replayed: boolean;
};

/** The same rarity colours as `snapfzz draws`. */
const RARITY: Record<string, "muted" | "info" | "warn" | "brand"> = { common: "muted", rare: "info", epic: "warn", legendary: "brand" };
const FRAME_MS = 70;
const SPIN_MS = 1200;

const group = (credits: string) => credits.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
const utc = (iso: string) => `${iso.slice(0, 16).replace("T", " ")} UTC`;

/** "in 1 h 05 min", "in 12 min", "now". */
export function inTime(iso: string | null, now: number): string {
  if (!iso) return "now";
  const m = Math.ceil((Date.parse(iso) - now) / 60_000);
  if (m <= 0) return "now";
  return m < 60 ? `in ${m} min` : `in ${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min`;
}

function bar(remaining: string, total: string, width = 20): string {
  const r = Number(remaining);
  const t = Number(total);
  const full = t > 0 && r > 0 ? Math.max(1, Math.round((r / t) * width)) : 0;
  return "█".repeat(full) + "░".repeat(width - full);
}

/** The status, signed in when the CLI is, public otherwise. */
async function load(app: App): Promise<Status> {
  try {
    return await app.api.get<Status>("billing", "/v1/jackpot");
  } catch (e) {
    if (e instanceof CliError && (e.code === "cli.not_signed_in" || e.code === "cli.credential_store")) {
      return app.api.get<Status>("billing", "/v1/jackpot", "none");
    }
    throw e;
  }
}

export const status = command<App>("jackpot", "1.0.0")
  .summary("Free jackpot: what is left in each pot and when you can spin.")
  .handle(async (_p, app) => {
    const s = await load(app);
    const { c } = app;
    const now = app.now();
    const you = s.you;
    const pots: [string, string][] = s.pots.map((p) => [
      p.name,
      `${c.brand(bar(p.remaining, p.total))} ${p.empty ? c.bad("empty") : `${group(p.remaining)} of ${group(p.total)} left`}${you?.pot === p.id ? c.muted(" · your pot") : ""}`,
    ]);
    const win = you?.wins[0];
    app.print(
      s,
      () =>
        [
          `${c.bold(s.name)} ${c.muted(`· every spin wins · credits last ${s.credit_expiry_hours} hours`)}`,
          "",
          kv([
            ...pots,
            ["Prizes", s.prizes.map((p) => `${c[RARITY[p.rarity] ?? "muted"](group(p.credits))} ${c.muted(`${p.weight}%`)}`).join("  ")],
            ["Your spins", you ? `${you.spins_left_today} left today · next spin ${inTime(you.next_spin_at, now)}` : c.muted("run snapfzz auth login to spin")],
            ["Your credits", win ? `${group(win.credits)} expire ${inTime(win.expires_at, now)}` : undefined],
          ], c),
        ].join("\n"),
      () => (you ? (you.next_spin_at ?? "now") : "signed out"),
    );
  });

/** The reel: prize amounts roll by on one line while the server decides. */
async function animate(app: App, prizes: Prize[], done: () => boolean): Promise<void> {
  const { c } = app;
  let shown = 0;
  let i = 0;
  while (!done() || shown < SPIN_MS) {
    const p = prizes[i % prizes.length]!;
    app.write(`\r${c.muted("spinning")}  ${c[RARITY[p.rarity] ?? "muted"](group(p.credits).padStart(5))} credits `);
    i += 1 + (i % 2);
    await app.sleep(FRAME_MS);
    shown += FRAME_MS;
  }
  app.write("\r\x1b[2K");
}

export const spin = command<App>("jackpot.spin", "1.0.0")
  .summary("Spin the free jackpot for the agent pot. Every spin wins credits.")
  .writes()
  .handle(async (_p, app) => {
    // One key for this spin: a retry after a refreshed token cannot spin twice.
    const headers = { "Idempotency-Key": `cli-${randomUUID()}` };
    const call = app.api.send<Spin>("billing", "/v1/jackpot/spin", "POST", {}, headers);
    let r: Spin;
    if (app.interactive && !app.quiet) {
      const prizes = (await load(app).catch(() => null))?.prizes ?? [];
      let settled = false;
      const watched = call.finally(() => {
        settled = true;
      });
      if (prizes.length) await Promise.all([animate(app, prizes, () => settled), watched.catch(() => undefined)]);
      r = await watched;
    } else r = await call;
    const { c } = app;
    const x = r.spin;
    const tint = c[RARITY[x.rarity ?? ""] ?? "muted"](x.rarity ?? "prize");
    const partial = x.credits !== x.prize ? c.muted(` (the pot had ${group(x.credits)} left)`) : "";
    app.print(
      r,
      () =>
        [
          `${tint}  ${c.bold(`${group(x.credits)} credits`)}${partial}`,
          "",
          c.muted(`Added to your bonus credits until ${utc(x.expires_at)}.`),
          c.muted(`${r.you.spins_left_today} ${r.you.spins_left_today === 1 ? "spin" : "spins"} left today. Next spin ${r.you.next_spin_at ? `at ${utc(r.you.next_spin_at)}` : "now"}.`),
        ].join("\n"),
      () => x.credits,
    );
  });

export default [status, spin];
