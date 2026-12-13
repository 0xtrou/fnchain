// Colour with graceful fallback: truecolor, then 256 colours, then 16, then none. No colour when the
// output is not a terminal, with NO_COLOR, `--no-color` or `--json`; FORCE_COLOR turns it back on.

export type Depth = 0 | 1 | 2 | 3;

export function colorDepth(env: NodeJS.ProcessEnv = process.env, isTTY = Boolean(process.stdout.isTTY)): Depth {
  if (env.NO_COLOR !== undefined && env.NO_COLOR !== "") return 0;
  const force = env.FORCE_COLOR;
  if (force === "0" || force === "false") return 0;
  if (!isTTY && force === undefined) return 0;
  if (env.TERM === "dumb" && force === undefined) return 0;
  if (force === "3" || env.COLORTERM === "truecolor" || env.COLORTERM === "24bit") return 3;
  if (env.WT_SESSION || env.TERM_PROGRAM === "iTerm.app" || env.TERM_PROGRAM === "vscode") return 3;
  if (force === "2" || /-256(color)?$/.test(env.TERM ?? "")) return 2;
  return 1;
}

export type Rgb = [number, number, number];

/** Brand colours (packages/design-system: teal #2bc4a8 to #1f9a84, and the light link #e8f3f0). */
export const BRAND = {
  accent: [43, 196, 168] as Rgb,
  deep: [31, 154, 132] as Rgb,
  mist: [232, 243, 240] as Rgb,
  ink: [23, 23, 23] as Rgb,
  muted: [140, 140, 140] as Rgb,
  ok: [34, 197, 94] as Rgb,
  warn: [234, 179, 8] as Rgb,
  bad: [239, 68, 68] as Rgb,
  info: [59, 130, 246] as Rgb,
};

function to256([r, g, b]: Rgb): number {
  if (r === g && g === b) return r < 8 ? 16 : r > 248 ? 231 : Math.round(((r - 8) / 247) * 24) + 232;
  const c = (v: number) => Math.round((v / 255) * 5);
  return 16 + 36 * c(r) + 6 * c(g) + c(b);
}

function to16([r, g, b]: Rgb): number {
  const bright = Math.max(r, g, b) > 200 ? 60 : 0;
  const bit = (v: number) => (v > 110 ? 1 : 0);
  return 30 + bright + (bit(b) << 2 | bit(g) << 1 | bit(r));
}

export type Paint = {
  depth: Depth;
  rgb(c: Rgb, s: string): string;
  bold(s: string): string;
  dim(s: string): string;
  brand(s: string): string;
  muted(s: string): string;
  ok(s: string): string;
  warn(s: string): string;
  bad(s: string): string;
  info(s: string): string;
  link(text: string, url: string): string;
};

export function paint(depth: Depth): Paint {
  const wrap = (open: string, close: string) => (s: string) => (depth === 0 ? s : `\x1b[${open}m${s}\x1b[${close}m`);
  const rgb = (c: Rgb, s: string) => {
    if (depth === 0) return s;
    const code = depth === 3 ? `38;2;${c[0]};${c[1]};${c[2]}` : depth === 2 ? `38;5;${to256(c)}` : String(to16(c));
    return `\x1b[${code}m${s}\x1b[39m`;
  };
  return {
    depth,
    rgb,
    bold: wrap("1", "22"),
    dim: wrap("2", "22"),
    brand: (s) => rgb(BRAND.accent, s),
    muted: (s) => rgb(BRAND.muted, s),
    ok: (s) => rgb(BRAND.ok, s),
    warn: (s) => rgb(BRAND.warn, s),
    bad: (s) => rgb(BRAND.bad, s),
    info: (s) => rgb(BRAND.info, s),
    link: (text, url) => (depth === 0 ? (text === url ? url : `${text} (${url})`) : `\x1b]8;;${url}\x1b\\${text}\x1b]8;;\x1b\\`),
  };
}

/** Visible width: ANSI colour and link sequences take no columns. */
export function width(s: string): number {
  // eslint-disable-next-line no-control-regex
  return [...s.replace(/\x1b\[[0-9;]*m/g, "").replace(/\x1b\]8;;[^\x1b]*\x1b\\/g, "")].length;
}

export const padEnd = (s: string, n: number) => s + " ".repeat(Math.max(0, n - width(s)));
