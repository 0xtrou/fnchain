// Builds the blog images: a text-free illustration + copy + official chain marks -> three files per post.
//
//   bun scripts/build-blog-covers.ts <raw-dir> [out-dir] [slug ...]
//
// <raw-dir> holds one <slug>.png per post (a square, text-free illustration made elsewhere). The script reads local
// files only: it calls no API and needs no keys. All words are drawn here, in Geist, from COVER_COPY in lib/blog/covers.ts,
// so they never come from the image model. Chain marks come from packages/design-system/brand/chains and are placed
// unmodified, each in a small rounded badge.
//
// Output, per post, in public/blog/covers:
//   <slug>.webp         1200x800, under 150 KB   thumbnail
//   <slug>-banner.webp  1600x640, under 200 KB   post hero banner
//   <slug>-social.jpg   1200x630                 Open Graph image
//
// sharp is a dependency of next and is not hoisted, so it is loaded from next's own folder. Its SVG renderer finds
// fonts through fontconfig, so a small fonts.conf that points at the Geist files is written to a temp folder first.
import { createRequire } from "node:module";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { BANNER_HEIGHT, BANNER_WIDTH, COVER_COPY, COVER_HEIGHT, COVER_SLUGS, COVER_WIDTH, SOCIAL_HEIGHT, SOCIAL_WIDTH } from "../lib/blog/covers";
import type { CoverCopy } from "../lib/blog/covers";

const web = resolve(import.meta.dir, "..");
const brand = join(web, "../design-system/brand");
const fontDir = join(web, "node_modules/geist/dist/fonts/geist-sans");
const fc = mkdtempSync(join(tmpdir(), "fonts-"));
writeFileSync(join(fc, "fonts.conf"), `<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig><dir>${fontDir}</dir><cachedir>${fc}</cachedir></fontconfig>`);
process.env.FONTCONFIG_FILE = join(fc, "fonts.conf");

type Layer = { input: Buffer; left: number; top: number; blend?: string };
type Img = {
  resize(w: number, h: number, o?: object): Img;
  composite(layers: Layer[]): Img;
  png(): Img;
  jpeg(o: object): Img;
  webp(o: object): Img;
  clone(): Img;
  toBuffer(): Promise<Buffer>;
  toFile(path: string): Promise<unknown>;
  metadata(): Promise<{ width?: number; height?: number }>;
  trim(o?: object): Img;
};
type SharpFn = (input: string | Buffer, o?: object) => Img;
const sharp = createRequire(createRequire(join(web, "package.json")).resolve("next/package.json"))("sharp") as SharpFn;

const rawDir = process.argv[2] ?? "";
if (!rawDir) {
  console.error("usage: bun scripts/build-blog-covers.ts <raw-dir> [out-dir] [slug ...]");
  process.exit(1);
}
const outDir = resolve(process.argv[3] ?? join(web, "public/blog/covers"));
const only = process.argv.slice(4);
mkdirSync(outDir, { recursive: true });

const ACCENT = "#2bc4a8";
const FONT = "Geist";
const M = 64; // safe margin on every side

type Kind = "thumb" | "banner" | "social";
type Spec = { w: number; h: number; art: number; artX: number; artY: number; eyebrowY: number; eyebrow: number; maxHead: number; sub: number; badge: number; badgesTopRight: boolean };

const SPECS: Record<Kind, Spec> = {
  thumb: { w: COVER_WIDTH, h: COVER_HEIGHT, art: 500, artX: 905, artY: 440, eyebrowY: 236, eyebrow: 26, maxHead: 80, sub: 34, badge: 56, badgesTopRight: true },
  banner: { w: BANNER_WIDTH, h: BANNER_HEIGHT, art: 520, artX: 1208, artY: 320, eyebrowY: 112, eyebrow: 22, maxHead: 80, sub: 32, badge: 52, badgesTopRight: false },
  social: { w: SOCIAL_WIDTH, h: SOCIAL_HEIGHT, art: 460, artX: 915, artY: 315, eyebrowY: 128, eyebrow: 22, maxHead: 66, sub: 28, badge: 48, badgesTopRight: false },
};

const esc = (s: string): string => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

const widthCache = new Map<string, number>();
/** Ink width of one line of text at 100px, measured by rendering it. Widths scale linearly with font size. */
async function width100(text: string, weight: number): Promise<number> {
  const key = `${weight}|${text}`;
  const hit = widthCache.get(key);
  if (hit !== undefined) return hit;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="220"><rect width="4000" height="220" fill="#000"/><text x="20" y="150" font-family="${FONT}" font-weight="${weight}" font-size="100" fill="#fff">${esc(text)}</text></svg>`;
  const trimmed = await sharp(Buffer.from(svg)).png().toBuffer();
  const meta = await sharp(await sharp(trimmed).trim({ threshold: 40 }).png().toBuffer()).metadata();
  const w = meta.width ?? 0;
  widthCache.set(key, w);
  return w;
}

/** Headline: one line, or two lines split where the longest line is shortest. Returns the largest size that fits. */
async function fitHeadline(text: string, maxW: number, maxSize: number): Promise<{ lines: string[]; size: number }> {
  const words = text.split(" ");
  let best: { lines: string[]; size: number } | undefined;
  for (let cut = words.length; cut >= 1; cut--) {
    const lines = cut === words.length ? [text] : [words.slice(0, cut).join(" "), words.slice(cut).join(" ")];
    const widest = Math.max(...(await Promise.all(lines.map((l) => width100(l, 700)))));
    const size = Math.min(maxSize, Math.floor((maxW / widest) * 100));
    if (!best || size > best.size || (size === best.size && lines.length < best.lines.length)) best = { lines, size };
  }
  if (!best) throw new Error(`cannot fit headline: ${text}`);
  return best;
}

/** Greedy wrap at a fixed size, at most `maxLines` lines. */
async function wrap(text: string, size: number, maxW: number, maxLines: number): Promise<string[]> {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(" ")) {
    const next = line ? `${line} ${word}` : word;
    if (line && ((await width100(next, 500)) * size) / 100 > maxW) {
      lines.push(line);
      line = word;
    } else line = next;
  }
  if (line) lines.push(line);
  if (lines.length > maxLines) throw new Error(`subline needs ${lines.length} lines: ${text}`);
  return lines;
}

const svgInner = (file: string): string => readFileSync(file, "utf8");

async function chainBadges(chains: CoverCopy["chains"], size: number): Promise<{ input: Buffer; width: number } | undefined> {
  if (chains.length === 0) return undefined;
  const gap = 10;
  const width = chains.length * size + (chains.length - 1) * gap;
  const layers: Layer[] = [];
  for (let i = 0; i < chains.length; i++) {
    const file = join(brand, "chains", `${chains[i]}.svg`);
    if (!existsSync(file)) throw new Error(`missing chain mark: ${file}`);
    const inner = Math.round(size * 0.62);
    const mark = await sharp(Buffer.from(svgInner(file)), { density: 480 }).resize(inner, inner, { fit: "inside" }).png().toBuffer();
    const m = await sharp(mark).metadata();
    const plate = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}"><rect x="0.5" y="0.5" width="${size - 1}" height="${size - 1}" rx="${Math.round(size * 0.28)}" fill="#141414" stroke="#ffffff" stroke-opacity="0.16"/></svg>`);
    layers.push({ input: await sharp(plate).composite([{ input: mark, left: Math.round((size - (m.width ?? inner)) / 2), top: Math.round((size - (m.height ?? inner)) / 2) }]).png().toBuffer(), left: i * (size + gap), top: 0 });
  }
  const blank = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${size}"/>`);
  return { input: await sharp(blank).composite(layers).png().toBuffer(), width };
}

/** The art with soft edges, so the plain background of the render melts into the page. */
async function feathered(file: string, size: number): Promise<Buffer> {
  const art = await sharp(file).resize(size, size, { fit: "cover" }).png().toBuffer();
  const mask = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}"><defs><radialGradient id="g" cx="50%" cy="50%" r="50%"><stop offset="0.72" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient></defs><rect width="${size}" height="${size}" fill="url(#g)"/></svg>`,
  );
  return sharp(art).composite([{ input: await sharp(mask).png().toBuffer(), left: 0, top: 0, blend: "dest-in" }]).png().toBuffer();
}

async function compose(kind: Kind, slug: string, copy: CoverCopy): Promise<Img> {
  const s = SPECS[kind];
  const textW = Math.round(0.55 * s.w) - M;
  const head = await fitHeadline(copy.headline, textW, s.maxHead);
  const subLines = await wrap(copy.subline, s.sub, textW, 2);
  const lh = Math.round(head.size * 1.08);
  const headTop = s.eyebrowY + 22;
  const firstBase = headTop + Math.round(head.size * 0.86);
  const lastBase = firstBase + (head.lines.length - 1) * lh;
  const subBase = lastBase + 22 + s.sub;
  const subLh = Math.round(s.sub * 1.3);
  const subEnd = subBase + (subLines.length - 1) * subLh;
  const badges = await chainBadges(copy.chains, s.badge);
  const icon = 40;
  const logoY = s.h - M - icon;

  const text = [
    `<text x="${M}" y="${s.eyebrowY}" font-family="${FONT}" font-weight="700" font-size="${s.eyebrow}" letter-spacing="3.5" fill="${ACCENT}">${esc(copy.eyebrow)}</text>`,
    ...head.lines.map((l, i) => `<text x="${M}" y="${firstBase + i * lh}" font-family="${FONT}" font-weight="700" font-size="${head.size}" letter-spacing="-1.2" fill="#ffffff">${esc(l)}</text>`),
    ...subLines.map((l, i) => `<text x="${M}" y="${subBase + i * subLh}" font-family="${FONT}" font-weight="500" font-size="${s.sub}" fill="#a1a1a1">${esc(l)}</text>`),
    `<text x="${M + icon + 12}" y="${logoY + 29}" font-family="${FONT}" font-weight="700" font-size="25" letter-spacing="-0.4"><tspan fill="${ACCENT}">fn</tspan><tspan fill="#ededed">chain</tspan></text>`,
  ].join("");
  const dots = `<pattern id="d" width="28" height="28" patternUnits="userSpaceOnUse"><circle cx="2" cy="2" r="1.1" fill="#fff" fill-opacity="0.075"/></pattern>`;
  const base = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${s.w}" height="${s.h}"><defs>${dots}</defs><rect width="${s.w}" height="${s.h}" fill="#0a0a0a"/><rect width="${s.w}" height="${s.h}" fill="url(#d)"/>${text}</svg>`);
  const glow = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${s.w}" height="${s.h}"><defs><radialGradient id="g" gradientUnits="userSpaceOnUse" cx="${s.artX}" cy="${s.artY}" r="${Math.round(s.art * 0.62)}"><stop offset="0" stop-color="${ACCENT}" stop-opacity="0.26"/><stop offset="1" stop-color="${ACCENT}" stop-opacity="0"/></radialGradient></defs><rect width="${s.w}" height="${s.h}" fill="url(#g)"/></svg>`,
  );
  const logo = await sharp(join(brand, "fnchain.svg"), { density: 300 }).resize(icon, icon).png().toBuffer();
  const art = await feathered(join(rawDir, `${slug}.png`), s.art);

  const layers: Layer[] = [
    { input: art, left: Math.round(s.artX - s.art / 2), top: Math.round(s.artY - s.art / 2) },
    { input: await sharp(glow).png().toBuffer(), left: 0, top: 0, blend: "screen" },
    { input: logo, left: M, top: logoY },
  ];
  if (badges) layers.push({ input: badges.input, left: s.badgesTopRight ? s.w - M - badges.width : M, top: s.badgesTopRight ? M : subEnd + 30 });
  return sharp(base).composite(layers);
}

async function save(img: Img, file: string, maxBytes: number): Promise<number> {
  let q = 86;
  do {
    await img.clone().webp({ quality: q, effort: 6 }).toFile(file);
    q -= 6;
  } while (statSync(file).size > maxBytes && q > 40);
  return statSync(file).size;
}

let failed = 0;
for (const slug of COVER_SLUGS) {
  if (only.length && !only.includes(slug)) continue;
  const copy = COVER_COPY[slug];
  if (!copy || !existsSync(join(rawDir, `${slug}.png`))) {
    console.error(`missing copy or raw image: ${slug}`);
    failed++;
    continue;
  }
  const thumb = await save(await compose("thumb", slug, copy), join(outDir, `${slug}.webp`), 150 * 1024);
  const banner = await save(await compose("banner", slug, copy), join(outDir, `${slug}-banner.webp`), 200 * 1024);
  await (await compose("social", slug, copy)).jpeg({ quality: 86, mozjpeg: true }).toFile(join(outDir, `${slug}-social.jpg`));
  console.log(`${slug} thumb ${(thumb / 1024).toFixed(0)} KB banner ${(banner / 1024).toFixed(0)} KB social ${(statSync(join(outDir, `${slug}-social.jpg`)).size / 1024).toFixed(0)} KB`);
}
if (failed) process.exit(1);
