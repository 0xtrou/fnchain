// Builds the blog cover thumbnails: raw illustration + official chain marks -> WebP 1200x800.
//
//   bun scripts/build-blog-covers.ts <raw-dir> [out-dir]
//
// <raw-dir> holds one <slug>.png per post (the illustrations, made elsewhere). The script reads local files only: it
// does not call any API and needs no keys. Chain marks come from packages/design-system/brand/chains/<chain>.svg and are placed
// unmodified in a dark badge in the reserved top-right corner. Posts that are not about a chain get no badge.
//
// sharp is a dependency of next and is not hoisted, so it is loaded from next's own folder.
import { createRequire } from "node:module";
import { existsSync, mkdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { COVER_CHAINS, COVER_HEIGHT, COVER_SLUGS, COVER_WIDTH } from "../lib/blog/covers";

const web = resolve(import.meta.dir, "..");
type Img = {
  resize(w: number, h: number, o?: object): Img;
  composite(layers: object[]): Img;
  png(): Img;
  webp(o: object): Img;
  clone(): Img;
  toBuffer(): Promise<Buffer>;
  toFile(path: string): Promise<unknown>;
  metadata(): Promise<{ width?: number; height?: number }>;
};
type SharpFn = (input: string | Buffer, o?: object) => Img;
const sharp = createRequire(createRequire(join(web, "package.json")).resolve("next/package.json"))("sharp") as SharpFn;

const rawDir = process.argv[2];
const outDir = resolve(process.argv[3] ?? join(web, "public/blog/covers"));
if (!rawDir) {
  console.error("usage: bun scripts/build-blog-covers.ts <raw-dir> [out-dir]");
  process.exit(1);
}
mkdirSync(outDir, { recursive: true });

const MAX_BYTES = 150 * 1024;
const MARGIN = 56; // from the top and right edges, inside the safe area of a 16:9 crop
const PAD = 22;
const GAP = 14;

/** Logo size for a badge with `n` marks: one row up to three, two rows beyond. */
const markSize = (n: number): number => (n === 1 ? 128 : n <= 3 ? 104 : 92);

async function badge(chains: readonly string[]): Promise<{ input: Buffer; left: number; top: number } | undefined> {
  if (chains.length === 0) return undefined;
  const size = markSize(chains.length);
  const perRow = chains.length <= 3 ? chains.length : Math.ceil(chains.length / 2);
  const rows = Math.ceil(chains.length / perRow);
  const w = PAD * 2 + perRow * size + (perRow - 1) * GAP;
  const h = PAD * 2 + rows * size + (rows - 1) * GAP;
  const plate = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect x="0.5" y="0.5" width="${w - 1}" height="${h - 1}" rx="26" fill="#0a0a0a" fill-opacity="0.92" stroke="#ffffff" stroke-opacity="0.16"/></svg>`,
  );
  const marks = await Promise.all(
    chains.map(async (chain, i) => {
      const file = join(web, "../design-system/brand/chains", `${chain}.svg`);
      if (!existsSync(file)) throw new Error(`missing chain mark: ${file}`);
      const input = await sharp(file, { density: 480 }).resize(size, size, { fit: "inside" }).png().toBuffer();
      const meta = await sharp(input).metadata();
      const col = i % perRow;
      const row = Math.floor(i / perRow);
      return {
        input,
        left: PAD + col * (size + GAP) + Math.round((size - (meta.width ?? size)) / 2),
        top: PAD + row * (size + GAP) + Math.round((size - (meta.height ?? size)) / 2),
      };
    }),
  );
  const input = await sharp(plate).composite(marks).png().toBuffer();
  return { input, left: COVER_WIDTH - MARGIN - w, top: MARGIN };
}

let failed = 0;
for (const slug of COVER_SLUGS) {
  const src = join(rawDir, `${slug}.png`);
  if (!existsSync(src)) {
    console.error(`missing raw image: ${src}`);
    failed++;
    continue;
  }
  const layers = [];
  const b = await badge(COVER_CHAINS[slug] ?? []);
  if (b) layers.push(b);
  const base = sharp(src).resize(COVER_WIDTH, COVER_HEIGHT, { fit: "cover" }).composite(layers);
  const out = join(outDir, `${slug}.webp`);
  let quality = 82;
  do {
    await base.clone().webp({ quality, effort: 6 }).toFile(out);
    quality -= 6;
  } while (statSync(out).size > MAX_BYTES && quality > 40);
  console.log(`${slug}.webp ${(statSync(out).size / 1024).toFixed(0)} KB ${(COVER_CHAINS[slug] ?? []).join(",") || "-"}`);
}
if (failed) process.exit(1);
