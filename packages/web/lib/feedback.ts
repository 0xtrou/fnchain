// Labels and small helpers for the Feedback page (ADR-032).
import { formatDay } from "./pricing";
import type { TicketAuthor, TicketKind, TicketStatus } from "./api/types";

export const KIND_LABELS: Record<TicketKind, string> = {
  bug: "Bug",
  wrong_result: "Wrong result",
  docs: "Docs",
  error_message: "Error message",
  feature: "Feature",
  idea: "Idea",
  other: "Other",
};
export const KIND_ORDER = Object.keys(KIND_LABELS) as TicketKind[];

export const STATUS_LABELS: Record<TicketStatus, string> = { open: "Open", answered: "Answered", closed: "Closed" };
export const STATUS_ORDER: TicketStatus[] = ["open", "answered", "closed"];

export const AUTHOR_LABELS: Record<TicketAuthor, string> = { agent: "Your agent", account: "You", team: "Fnchain team" };

export const isKind = (v: string | undefined): v is TicketKind => !!v && v in KIND_LABELS;
export const isStatus = (v: string | undefined): v is TicketStatus => !!v && v in STATUS_LABELS;

export type FeedbackFilters = { status?: TicketStatus; kind?: TicketKind; q?: string; t?: string };

/** `/app/feedback` with the filters and the open ticket in the query. */
export function feedbackHref(f: FeedbackFilters): string {
  const p = new URLSearchParams();
  if (f.status) p.set("status", f.status);
  if (f.kind) p.set("kind", f.kind);
  if (f.q) p.set("q", f.q);
  if (f.t) p.set("t", f.t);
  const s = p.toString();
  return s ? `/app/feedback?${s}` : "/app/feedback";
}

const utcDay = (d: Date) => Math.floor(d.getTime() / 86_400_000);

/** "Today", "Yesterday" or "5 Dec" (with the year when it is not this year). UTC, so the server and the browser agree. */
export function dayLabel(iso: string, now = new Date()): string {
  const d = new Date(iso);
  const diff = utcDay(now) - utcDay(d);
  if (diff === 0) return "Today";
  if (diff === 1) return "Yesterday";
  return formatDay(d, d.getUTCFullYear() !== now.getUTCFullYear());
}

/** The time of day for today's messages in a list, the day otherwise. */
export function listTime(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (utcDay(now) === utcDay(d)) return `${String(d.getUTCHours()).padStart(2, "0")}:${String(d.getUTCMinutes()).padStart(2, "0")}`;
  return formatDay(d, d.getUTCFullYear() !== now.getUTCFullYear());
}

export const clockTime = (iso: string) => {
  const d = new Date(iso);
  return `${String(d.getUTCHours()).padStart(2, "0")}:${String(d.getUTCMinutes()).padStart(2, "0")}`;
};

/** Messages grouped by UTC day, in order. */
export function groupByDay<T extends { created_at: string }>(items: T[]): { key: string; label: string; items: T[] }[] {
  const out: { key: string; label: string; items: T[] }[] = [];
  for (const m of items) {
    const key = new Date(m.created_at).toISOString().slice(0, 10);
    const last = out[out.length - 1];
    if (last && last.key === key) last.items.push(m);
    else out.push({ key, label: dayLabel(m.created_at), items: [m] });
  }
  return out;
}
