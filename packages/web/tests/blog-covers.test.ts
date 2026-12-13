import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { posts } from "../lib/blog";
import { COVER_COPY, COVER_SLUGS, bannerSrc, coverAlt, coverSrc, hasCover, socialSrc } from "../lib/blog/covers";
import { evmMainnets, evmTestnets } from "../lib/networks";

const dir = join(import.meta.dir, "../public/blog/covers");
const chainsDir = join(import.meta.dir, "../../design-system/brand/chains");
const file = (src: string): string => join(import.meta.dir, "../public", src);

// The same words the post tests ban (tests/blog.test.ts), applied to the words printed on the images.
const BANNED = [/crypto/i, /mining/i, /airdrop/i, /\bunlock/i, /seamless/i, /supercharge/i, /revolution/i, /in today/i, /placeholder/i, /\bTO[D]O\b/, /\bFIX[M]E\b/, /coming soon/i, /for\s+now/i, /x402/i, /—/, /!/, /revolutionary/i, /game.?chang/i, /next.?gen/i];

const words = (s: string): number => s.trim().split(/\s+/).length;

/** Width and height of a lossy WebP (VP8 chunk). */
function webpSize(b: Buffer): { w: number; h: number } {
  expect(b.subarray(0, 4).toString()).toBe("RIFF");
  expect(b.subarray(8, 12).toString()).toBe("WEBP");
  expect(b.subarray(12, 16).toString()).toBe("VP8 ");
  return { w: b.readUInt16LE(26) & 0x3fff, h: b.readUInt16LE(28) & 0x3fff };
}

/** Width and height of a JPEG, from its first start-of-frame marker. */
function jpegSize(b: Buffer): { w: number; h: number } {
  expect(b[0]).toBe(0xff);
  expect(b[1]).toBe(0xd8);
  let i = 2;
  while (i < b.length) {
    expect(b[i]).toBe(0xff);
    const marker = b[i + 1]!;
    const len = b.readUInt16BE(i + 2);
    if (marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc) return { h: b.readUInt16BE(i + 5), w: b.readUInt16BE(i + 7) };
    i += 2 + len;
  }
  throw new Error("no frame header");
}

describe("blog covers", () => {
  test("every post has a thumbnail, a banner and a social image", () => {
    for (const p of posts) {
      expect({ slug: p.slug, listed: hasCover(p.slug) }).toEqual({ slug: p.slug, listed: true });
      for (const src of [coverSrc(p.slug), bannerSrc(p.slug), socialSrc(p.slug)]) expect({ src, exists: existsSync(file(src)) }).toEqual({ src, exists: true });
    }
  });
  test("the folder holds exactly the files the list names", () => {
    const expected = COVER_SLUGS.flatMap((s) => [`${s}.webp`, `${s}-banner.webp`, `${s}-social.jpg`]).sort();
    expect(readdirSync(dir).sort()).toEqual(expected);
    expect(new Set(COVER_SLUGS).size).toBe(COVER_SLUGS.length);
  });
  test("dimensions and sizes", () => {
    for (const slug of COVER_SLUGS) {
      const thumb = readFileSync(file(coverSrc(slug)));
      const banner = readFileSync(file(bannerSrc(slug)));
      const social = readFileSync(file(socialSrc(slug)));
      expect({ slug, ...webpSize(thumb) }).toEqual({ slug, w: 1200, h: 800 });
      expect({ slug, ...webpSize(banner) }).toEqual({ slug, w: 1600, h: 640 });
      expect({ slug, ...jpegSize(social) }).toEqual({ slug, w: 1200, h: 630 });
      expect({ slug, ok: thumb.length < 150 * 1024 }).toEqual({ slug, ok: true });
      expect({ slug, ok: banner.length < 200 * 1024 }).toEqual({ slug, ok: true });
      expect({ slug, ok: statSync(file(socialSrc(slug))).size < 300 * 1024 }).toEqual({ slug, ok: true });
    }
  });
});

describe("cover copy", () => {
  test("every post has copy, and the eyebrow is its category", () => {
    expect(Object.keys(COVER_COPY).sort()).toEqual(posts.map((p) => p.slug).sort());
    for (const p of posts) expect({ slug: p.slug, eyebrow: String(COVER_COPY[p.slug]?.eyebrow) }).toEqual({ slug: p.slug, eyebrow: p.category.toUpperCase() });
  });
  test("headlines are 2 to 6 words, sublines at most 8, both sentence case", () => {
    for (const [slug, c] of Object.entries(COVER_COPY)) {
      expect({ slug, n: words(c.headline), ok: words(c.headline) >= 2 && words(c.headline) <= 6 }).toEqual({ slug, n: words(c.headline), ok: true });
      expect({ slug, n: words(c.subline), ok: words(c.subline) <= 8 }).toEqual({ slug, n: words(c.subline), ok: true });
      expect(c.headline[0]).toMatch(/[A-Z]/);
      expect(c.headline.endsWith(".")).toBe(false);
    }
  });
  test("the copy passes the banned-words list", () => {
    for (const [slug, c] of Object.entries(COVER_COPY)) {
      const text = `${c.headline}\n${c.subline}`;
      for (const re of BANNED) expect({ slug, re: String(re), hit: re.test(text) }).toEqual({ slug, re: String(re), hit: false });
    }
  });
  test("numbers in the copy match the config", () => {
    const networks = COVER_COPY["the-evm-networks-fnchain-supports"]!;
    expect(networks.headline).toContain(`${evmMainnets.length + evmTestnets.length} EVM networks`);
    expect(networks.subline).toBe(`${evmMainnets.length} mainnets and ${evmTestnets.length} test networks.`);
    expect(COVER_COPY["batch-calls-multicall3-and-safe-multisend"]!.headline).toContain("256");
  });
  test("alt text is the headline and the subline", () => {
    expect(coverAlt("what-a-call-costs", "x")).toBe("Pay only for calls that work. Credits by tier. Failed calls are free.");
    expect(coverAlt("no-such-post", "Fallback")).toBe("Fallback");
  });
});

describe("chain marks on covers", () => {
  const readme = readFileSync(join(chainsDir, "README.md"), "utf8");
  const used = new Set(Object.values(COVER_COPY).flatMap((c) => c.chains));
  test("every mark a cover uses exists as an SVG with a source in the README", () => {
    expect(used.size).toBeGreaterThan(0);
    for (const chain of used) {
      const f = join(chainsDir, `${chain}.svg`);
      expect({ chain, exists: existsSync(f) }).toEqual({ chain, exists: true });
      expect(readFileSync(f, "utf8")).toContain("<svg");
      expect(readme).toMatch(new RegExp(`\`${chain}\\.svg\`[^\\n]*https://`));
    }
  });
  test("the Base mark is not used and not shipped", () => {
    expect([...used] as string[]).not.toContain("base");
    expect(existsSync(join(chainsDir, "base.svg"))).toBe(false);
  });
  test("only the networks post has several marks, and generic posts have none", () => {
    for (const [slug, c] of Object.entries(COVER_COPY)) {
      if (slug !== "the-evm-networks-fnchain-supports") expect(c.chains.length).toBeLessThanOrEqual(1);
      expect(c.chains.length).toBeLessThanOrEqual(5);
    }
    for (const slug of ["what-a-call-costs", "introducing-the-fnchain-mcp-server", "errors-your-agent-can-act-on", "every-major-version-of-an-api-is-a-product"]) {
      expect(COVER_COPY[slug]!.chains).toEqual([]);
    }
  });
});
