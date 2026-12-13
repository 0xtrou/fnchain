// Display helpers for the free jackpot page (DEC-070). Pure, so tests cover them.
import { formatCredits } from "./credits";

/** "3:59:12" or "12:05" for a duration in ms; "0:00" once it has passed. */
export function countdown(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
}

/** Share of a pot left, 0 to 100, never a sliver that rounds to nothing while credits remain. */
export function potPercent(remaining: number, total: number): number {
  if (total <= 0 || remaining <= 0) return 0;
  return Math.max(1, Math.min(100, (remaining / total) * 100));
}

/** "250 credits" from millicredits. */
export const creditsText = (mc: number): string => `${formatCredits(mc)} credits`;

/** "just now", "5 min ago", "3 h ago". */
export function ago(iso: string, now: number): string {
  const s = Math.max(0, Math.round((now - Date.parse(iso)) / 1000));
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86_400) return `${Math.floor(s / 3600)} h ago`;
  return `${Math.floor(s / 86_400)} d ago`;
}

/** The pot names people see: the config says Humans and Agents. */
export const potLabel = (pots: { id: string; name: string }[], id: string): string => pots.find((p) => p.id === id)?.name ?? id;

/** The agents' one-liner shown on the page. */
export const AGENT_COMMAND = "npm i -g @fnchain/cli && fnchain auth login && fnchain jackpot spin";

/** The fan's order: smaller prizes on the left and right, the biggest in the centre. */
export function fanOrder<T extends { credits: number }>(prizes: T[]): T[] {
  const asc = [...prizes].sort((a, b) => a.credits - b.credits);
  const top = asc.pop();
  if (!top) return [];
  const half = Math.ceil(asc.length / 2);
  return [...asc.slice(0, half), top, ...asc.slice(half)];
}

/** The status line when the account gets no free spins (DEC-072): a disposable address, or a second account of one mailbox. */
export function noFreeSpins(block: string | null | undefined): string {
  return block === "same_mailbox" ? "This mailbox spins in its first account." : "Free spins need a permanent email address.";
}
