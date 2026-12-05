// Short constructors so a post reads as a list of blocks. Inline markup inside text: `code` and [label](url).
import type { Block } from "./types";

export const slugify = (s: string): string =>
  s
    .toLowerCase()
    .replace(/`/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");

export const h2 = (text: string): Block => ({ t: "h2", id: slugify(text), text });
export const h3 = (text: string): Block => ({ t: "h3", id: slugify(text), text });
export const p = (text: string): Block => ({ t: "p", text });
export const ul = (...items: string[]): Block => ({ t: "ul", items });
export const ol = (...items: string[]): Block => ({ t: "ol", items });
export const note = (text: string): Block => ({ t: "note", text });
export const code = (text: string, opts: { lang?: string; title?: string } = {}): Block => ({ t: "code", text: text.replace(/\n$/, ""), ...opts });
export const json = (value: unknown, title?: string): Block => ({ t: "code", lang: "json", title, text: JSON.stringify(value, null, 2) });
export const table = (head: string[], ...rows: string[][]): Block => ({ t: "table", head, rows });

/** Keep the listed keys of an object, in the order given. */
export function pick<T extends Record<string, unknown>>(o: T, keys: string[]): Record<string, unknown> {
  return Object.fromEntries(keys.filter((k) => k in o).map((k) => [k, o[k]]));
}

/** Shorten a long 0x string for display: the first `head` characters, then "…". */
export const clip = (hex: string, head = 74): string => (hex.length > head ? `${hex.slice(0, head)}…` : hex);

export function plain(text: string): string {
  return text.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1").replace(/`/g, "");
}

export function blockWords(b: Block): number {
  const count = (s: string) => plain(s).split(/\s+/).filter(Boolean).length;
  switch (b.t) {
    case "h2":
    case "h3":
    case "p":
    case "note":
      return count(b.text);
    case "ul":
    case "ol":
      return b.items.reduce((n, i) => n + count(i), 0);
    case "table":
      return [b.head, ...b.rows].flat().reduce((n, c) => n + count(c), 0);
    case "code":
      return 0;
  }
}
