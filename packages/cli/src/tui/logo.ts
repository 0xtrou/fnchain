// The Fnchain mark in the terminal: the slate tile and the two interlocked links of
// packages/design-system/brand/fnchain.svg, drawn by hand as 12 by 12 pixel art. A scaled-down
// vector looks broken in a terminal (half-covered edge pixels turn muddy, uneven steps show), so every
// pixel is placed and solid, and each diagonal steps one pixel per row. Each character cell holds
// two pixels ("▀" with a foreground and a background colour), so the mark is 12 columns by 6 rows.
import { BRAND, type Depth, type Rgb, paint } from "./color";

// " " outside the tile, "." tile, "#" teal link, "w" light link.
export const ART = [
  " .......... ",
  "............",
  "......####..",
  ".....##..##.",
  "....w##..##.",
  "...ww.####..",
  "..ww..ww....",
  ".ww..ww.....",
  ".ww.ww......",
  "..www.......",
  "............",
  " .......... ",
] as const;

export const SIZE = ART.length;

const mix = (a: Rgb, b: Rgb, t: number): Rgb => [0, 1, 2].map((i) => Math.round(a[i]! + (b[i]! - a[i]!) * t)) as Rgb;
const TILE_TOP: Rgb = [24, 41, 45];
const TILE_BOTTOM: Rgb = [11, 20, 22];

/** One pixel: null outside the tile. The tile and the teal link each carry a top-to-bottom gradient. */
export function pixel(x: number, y: number): Rgb | null {
  const ch = ART[y]?.[x];
  if (ch === undefined || ch === " ") return null;
  const t = y / (SIZE - 1);
  if (ch === "#") return mix(BRAND.accent, BRAND.deep, t);
  if (ch === "w") return BRAND.mist;
  return mix(TILE_TOP, TILE_BOTTOM, t);
}

/** The mark as lines of text. Without colour it falls back to the links in `#`. */
export function logo(depth: Depth): string[] {
  const c = paint(depth);
  const lines: string[] = [];
  for (let row = 0; row < SIZE; row += 2) {
    let line = "";
    for (let col = 0; col < SIZE; col++) {
      const top = pixel(col, row);
      const bottom = pixel(col, row + 1);
      if (depth === 0) {
        line += /[#w]/.test(ART[row]![col]!) || /[#w]/.test(ART[row + 1]![col]!) ? "#" : " ";
        continue;
      }
      line += cell(top, bottom, depth, c.rgb);
    }
    lines.push(depth === 0 ? line.trimEnd() : line);
  }
  return lines;
}

function bg(color: Rgb, depth: Depth): string {
  if (depth === 3) return `\x1b[48;2;${color[0]};${color[1]};${color[2]}m`;
  const fg = paint(depth).rgb(color, "x");
  const code = /\x1b\[([0-9;]+)m/.exec(fg)?.[1] ?? "";
  return depth === 2 ? `\x1b[${code.replace(/^38;5/, "48;5")}m` : `\x1b[${Number(code) + 10}m`;
}

function cell(top: Rgb | null, bottom: Rgb | null, depth: Depth, rgb: (c: Rgb, s: string) => string): string {
  if (!top && !bottom) return " ";
  if (top && !bottom) return rgb(top, "▀");
  if (!top && bottom) return rgb(bottom, "▄");
  return `${bg(bottom!, depth)}${rgb(top!, "▀")}\x1b[49m`;
}
