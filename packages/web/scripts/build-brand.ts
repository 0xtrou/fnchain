// Renders the Fnchain brand PNGs from the SVG sources in packages/design-system/brand.
//
//   bun scripts/build-brand.ts
//
// Sources (hand-written, the single source of truth): fnchain.svg (the mark), fnchain-lockup-light.svg and
// fnchain-lockup-dark.svg (mark and wordmark). Output, next to them: fnchain-<size>.png for the favicon and app
// icon sizes, and a PNG of each lockup. The wordmark is set in Geist, so a small fonts.conf that points at the Geist
// files is written to a temp folder first. sharp is a dependency of next and is not hoisted, so it is loaded from
// next's own folder (as in build-blog-covers.ts).
import { createRequire } from "node:module";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

type Img = { resize(w: number, h?: number): Img; png(): Img; toFile(path: string): Promise<unknown> };
type SharpFn = (input: string, o?: object) => Img;

const web = resolve(import.meta.dir, "..");
const brand = join(web, "../design-system/brand");
const fontDir = join(web, "node_modules/geist/dist/fonts/geist-sans");
const fc = mkdtempSync(join(tmpdir(), "fonts-"));
writeFileSync(join(fc, "fonts.conf"), `<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig><dir>${fontDir}</dir><cachedir>${fc}</cachedir></fontconfig>`);
process.env.FONTCONFIG_FILE = join(fc, "fonts.conf");
const sharp = createRequire(createRequire(join(web, "package.json")).resolve("next/package.json"))("sharp") as SharpFn;

export const ICON_SIZES = [16, 32, 48, 64, 128, 180, 192, 256, 512, 1024] as const;

for (const size of ICON_SIZES) {
  await sharp(join(brand, "fnchain.svg"), { density: Math.max(72, (size / 512) * 72 * 2) }).resize(size, size).png().toFile(join(brand, `fnchain-${size}.png`));
}
for (const theme of ["light", "dark"]) {
  await sharp(join(brand, `fnchain-lockup-${theme}.svg`), { density: 72 }).png().toFile(join(brand, `fnchain-lockup-${theme}.png`));
}
console.log(`brand: ${ICON_SIZES.length} icon sizes and 2 lockups written to ${brand}`);
