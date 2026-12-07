import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { posts } from "../lib/blog";
import { COVER_CHAINS, COVER_SLUGS, coverSrc, hasCover } from "../lib/blog/covers";

const dir = join(import.meta.dir, "../public/blog/covers");

describe("blog covers", () => {
  test("every post has a cover file", () => {
    for (const p of posts) {
      expect({ slug: p.slug, listed: hasCover(p.slug) }).toEqual({ slug: p.slug, listed: true });
      expect({ slug: p.slug, file: existsSync(join(dir, `${p.slug}.webp`)) }).toEqual({ slug: p.slug, file: true });
    }
  });
  test("the cover list and the folder match, with no stray files", () => {
    const files = readdirSync(dir).filter((f) => f.endsWith(".webp")).map((f) => f.replace(/\.webp$/, "")).sort();
    expect(files).toEqual([...COVER_SLUGS].sort());
    expect(readdirSync(dir).length).toBe(files.length);
    expect(new Set(COVER_SLUGS).size).toBe(COVER_SLUGS.length);
  });
  test("covers are lossy WebP, 1200x800 and under 150 KB", () => {
    for (const slug of COVER_SLUGS) {
      const path = join(dir, `${slug}.webp`);
      expect({ slug, ok: statSync(path).size < 150 * 1024 }).toEqual({ slug, ok: true });
      const b = readFileSync(path);
      expect(b.subarray(0, 4).toString()).toBe("RIFF");
      expect(b.subarray(8, 12).toString()).toBe("WEBP");
      expect(b.subarray(12, 16).toString()).toBe("VP8 ");
      // Width and height are 14-bit values after the VP8 start code.
      expect(b.readUInt16LE(26) & 0x3fff).toBe(1200);
      expect(b.readUInt16LE(28) & 0x3fff).toBe(800);
    }
  });
  test("cover paths are public URLs", () => {
    expect(coverSrc("rlp-explained")).toBe("/blog/covers/rlp-explained.webp");
    expect(hasCover("no-such-post")).toBe(false);
  });
  test("every chain mark a cover uses exists, is an SVG and has a source in the README", () => {
    const chains = join(import.meta.dir, "../../design-system/brand/chains");
    const readme = readFileSync(join(chains, "README.md"), "utf8");
    const used = new Set(Object.values(COVER_CHAINS).flat());
    expect(used.size).toBeGreaterThan(0);
    for (const chain of used) {
      const file = join(chains, `${chain}.svg`);
      expect({ chain, exists: existsSync(file) }).toEqual({ chain, exists: true });
      expect(readFileSync(file, "utf8")).toContain("<svg");
      expect(readme).toContain(`\`${chain}.svg\``);
      expect(readme).toMatch(new RegExp(`\\\`${chain}\\.svg\\\`[^\\n]*https://`));
    }
  });
  test("cover chains only name posts that exist", () => {
    for (const slug of Object.keys(COVER_CHAINS)) expect(hasCover(slug)).toBe(true);
    expect(COVER_CHAINS["the-evm-networks-snapfzz-supports"]?.length).toBeLessThanOrEqual(6);
  });
});
