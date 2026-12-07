// Draws every share image into public/og before `next build` (MEM-058).
//
//   bun scripts/build-og.ts [out-dir]
//
// One 1200x630 PNG per public page, from lib/seo/og-images.ts, drawn by the same renderOg and renderJackpotOg code
// the pages used to call at request time. OpenNext copies public/ into the Worker's static assets, so Cloudflare
// serves the files without running the Worker. public/og is gitignored and rebuilt from scratch every time, so the
// images always match the catalog and the pricing config of the build.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { renderOg } from "../lib/og";
import { renderJackpotOg } from "../lib/og-jackpot";
import { OG_DIR, OG_HEIGHT, OG_WIDTH, ogImages, type OgImage } from "../lib/seo/og-images";

const out = path.resolve(process.argv[2] ?? path.join(import.meta.dir, "../public", OG_DIR));

/** Width and height from the PNG header (IHDR follows the 8-byte signature and the chunk length and type). */
function pngSize(buf: Uint8Array): { width: number; height: number } {
  const v = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  return { width: v.getUint32(16), height: v.getUint32(20) };
}

async function draw(img: OgImage): Promise<Uint8Array> {
  const res = img.draw.kind === "jackpot" ? await renderJackpotOg() : await renderOg(img.draw.card);
  const buf = new Uint8Array(await res.arrayBuffer());
  const { width, height } = pngSize(buf);
  if (width !== OG_WIDTH || height !== OG_HEIGHT) throw new Error(`${img.file}: ${width}x${height}, want ${OG_WIDTH}x${OG_HEIGHT}`);
  return buf;
}

const started = performance.now();
const images = ogImages();
rmSync(out, { recursive: true, force: true });
let bytes = 0;
// A few at a time: the drawing is CPU-bound, and the fonts are read once.
const queue = [...images];
await Promise.all(
  Array.from({ length: 4 }, async () => {
    for (let img = queue.shift(); img; img = queue.shift()) {
      const file = path.join(out, img.file.slice(`/${OG_DIR}/`.length));
      const buf = await draw(img);
      mkdirSync(path.dirname(file), { recursive: true });
      writeFileSync(file, buf);
      bytes += buf.byteLength;
    }
  }),
);
const secs = ((performance.now() - started) / 1000).toFixed(1);
console.log(`og: ${images.length} images, ${(bytes / 1024 / 1024).toFixed(1)} MB in ${path.relative(process.cwd(), out) || out} (${secs} s)`);
