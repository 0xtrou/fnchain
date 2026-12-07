// The free jackpot's replies (DEC-070) carry credit strings; the app holds millicredits (ADR-029).
import { toMc } from "../credits";
import type { JackpotSpin, JackpotStatus } from "./types";

type Wire = string | number;
type Mcs<T, K extends keyof T> = Omit<T, K> & { [P in K]: Wire };

export type WireStatus = Omit<JackpotStatus, "total" | "pots" | "prizes" | "recent" | "you"> & {
  total: { total: Wire; remaining: Wire };
  pots: Mcs<JackpotStatus["pots"][number], "total" | "remaining">[];
  prizes: Mcs<JackpotStatus["prizes"][number], "credits">[];
  recent: Mcs<JackpotStatus["recent"][number], "credits">[];
  you: (Omit<NonNullable<JackpotStatus["you"]>, "wins"> & { wins: Mcs<NonNullable<JackpotStatus["you"]>["wins"][number], "prize" | "credits">[] }) | null;
};
export type WireSpin = Omit<JackpotSpin, "spin"> & { spin: Mcs<JackpotSpin["spin"], "prize" | "credits" | "pot_remaining"> };

export function jackpotStatusMc(s: WireStatus): JackpotStatus {
  return {
    ...s,
    total: { total: toMc(s.total.total), remaining: toMc(s.total.remaining) },
    pots: s.pots.map((p) => ({ ...p, total: toMc(p.total), remaining: toMc(p.remaining) })),
    prizes: s.prizes.map((p) => ({ ...p, credits: toMc(p.credits) })),
    recent: s.recent.map((w) => ({ ...w, credits: toMc(w.credits) })),
    you: s.you ? { ...s.you, wins: s.you.wins.map((w) => ({ ...w, prize: toMc(w.prize), credits: toMc(w.credits) })) } : null,
  };
}

export function jackpotSpinMc(r: WireSpin): JackpotSpin {
  return { ...r, spin: { ...r.spin, prize: toMc(r.spin.prize), credits: toMc(r.spin.credits), pot_remaining: toMc(r.spin.pot_remaining) } };
}
