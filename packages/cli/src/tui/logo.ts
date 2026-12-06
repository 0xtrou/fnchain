// The Snapfzz mark in the terminal, drawn from the same shapes as packages/web/public/brand/snapfzz-api.svg:
// the dark rounded tile and the bolt with its orange gradient. Each character cell holds two pixels
// ("▀" with a foreground and a background colour), so a 40 by 40 raster is 40 columns by 20 rows.
// Edges are supersampled 8 by 8 and blended in linear light, so diagonals read smooth, not stepped.
import { BRAND, type Depth, type Rgb, paint } from "./color";

const VIEW = 512;
const BOLT: [number, number][] = [[290, 110], [150, 270], [250, 270], [210, 430], [370, 230], [260, 230]];
const TILE = { x: 32, y: 32, size: 448, r: 112 };

function inBolt(x: number, y: number): boolean {
  let inside = false;
  for (let i = 0, j = BOLT.length - 1; i < BOLT.length; j = i++) {
    const [xi, yi] = BOLT[i]!;
    const [xj, yj] = BOLT[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

function inTile(x: number, y: number): boolean {
  const { x: tx, y: ty, size, r } = TILE;
  if (x < tx || y < ty || x > tx + size || y > ty + size) return false;
  const cx = Math.min(Math.max(x, tx + r), tx + size - r);
  const cy = Math.min(Math.max(y, ty + r), ty + size - r);
  return (x - cx) ** 2 + (y - cy) ** 2 <= r * r;
}

const mix = (a: Rgb, b: Rgb, t: number): Rgb => [0, 1, 2].map((i) => Math.round(a[i]! + (b[i]! - a[i]!) * t)) as Rgb;
const toLinear = (v: number) => (v / 255) ** 2.2;
const toSrgb = (v: number) => Math.round(255 * v ** (1 / 2.2));
/** Blend by coverage in linear light: a half-covered edge looks half as bright, not muddy. */
const blend = (a: Rgb, b: Rgb, t: number): Rgb => [0, 1, 2].map((i) => toSrgb(toLinear(a[i]!) + (toLinear(b[i]!) - toLinear(a[i]!)) * t)) as Rgb;
const TILE_TOP: Rgb = [34, 34, 34];
const TILE_BOTTOM: Rgb = [10, 10, 10];

const SUB = 8;
/** Sizes tried, largest first, until the mark fits beside the facts. */
export const SIZES = [40, 32, 24] as const;

/** One pixel: null outside the tile. 64 samples per pixel; edges blend by coverage. */
export function pixel(px: number, py: number, size: number): Rgb | null {
  const step = VIEW / size;
  let bolt = 0;
  let tile = 0;
  for (let i = 0; i < SUB; i++) {
    for (let j = 0; j < SUB; j++) {
      const x = (px + (i + 0.5) / SUB) * step;
      const y = (py + (j + 0.5) / SUB) * step;
      if (inBolt(x, y)) bolt++;
      else if (inTile(x, y)) tile++;
    }
  }
  const n = SUB * SUB;
  if (bolt + tile < n / 2) return null;
  const t = (px + py) / (2 * size);
  const dark = mix(TILE_TOP, TILE_BOTTOM, t);
  return blend(dark, mix(BRAND.orange, BRAND.deep, t), bolt / (bolt + tile));
}

/** The mark as lines of text. Without colour it falls back to a plain bolt in `#`. */
export function logo(depth: Depth, size: number = SIZES[0]): string[] {
  const c = paint(depth);
  const lines: string[] = [];
  for (let row = 0; row < size; row += 2) {
    let line = "";
    for (let col = 0; col < size; col++) {
      const top = pixel(col, row, size);
      const bottom = pixel(col, row + 1, size);
      if (depth === 0) {
        const isBolt = (p: Rgb | null) => p !== null && p[0] > 140;
        line += isBolt(top) || isBolt(bottom) ? "#" : " ";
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
