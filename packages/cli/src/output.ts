// Printing: JSON for scripts (`--json`), tables and key-value blocks for people. Text goes to stdout,
// progress and hints to stderr, so `fnchain keys list --json | jq` stays clean.
import { type Paint, padEnd, width } from "./tui/color";

export type Column<T> = { head: string; get: (row: T) => string; align?: "right" };

export function table<T>(rows: T[], cols: Column<T>[], c: Paint): string {
  if (rows.length === 0) return c.muted("Nothing to show.");
  const cells = rows.map((r) => cols.map((col) => col.get(r)));
  const widths = cols.map((col, i) => Math.max(width(col.head), ...cells.map((row) => width(row[i]!))));
  const line = (vals: string[]) =>
    vals
      .map((v, i) => (cols[i]!.align === "right" ? " ".repeat(widths[i]! - width(v)) + v : i === vals.length - 1 ? v : padEnd(v, widths[i]!)))
      .join("  ")
      .trimEnd();
  return [c.muted(line(cols.map((col) => col.head))), ...cells.map(line)].join("\n");
}

export function kv(pairs: [string, string | null | undefined][], c: Paint): string {
  const shown = pairs.filter(([, v]) => v !== undefined);
  const w = Math.max(0, ...shown.map(([k]) => width(k)));
  return shown.map(([k, v]) => `${c.muted(padEnd(k, w))}  ${v ?? c.muted("none")}`).join("\n");
}

export const day = (iso: string | null | undefined) => (iso ? iso.slice(0, 10) : "");
export const time = (iso: string | null | undefined) => (iso ? iso.replace("T", " ").slice(0, 16) : "");
export const usd = (cents: number | null | undefined) => (cents === null || cents === undefined ? "" : `$${(cents / 100).toFixed(2)}`);

export function ago(iso: string | null | undefined, now = Date.now()): string {
  if (!iso) return "never";
  const s = Math.max(0, Math.round((now - Date.parse(iso)) / 1000));
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 48 * 3600) return `${Math.round(s / 3600)} h ago`;
  return `${Math.round(s / 86400)} days ago`;
}

export function until(ms: number, now = Date.now()): string {
  const s = Math.round((ms - now) / 1000);
  if (s <= 0) return "expired";
  if (s < 3600) return `in ${Math.max(1, Math.round(s / 60))} min`;
  if (s < 48 * 3600) return `in ${Math.round(s / 3600)} h`;
  return `in ${Math.round(s / 86400)} days`;
}
