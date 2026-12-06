import { describe, expect, test } from "bun:test";
import { blocksOf, postBySlug, posts, wordCount } from "../lib/blog";
import { plain } from "../lib/blog/build";
import { MAX_DESCRIPTION, MAX_TITLE, TITLE_SUFFIX } from "../lib/seo/metadata";

const today = "2026-12-05";
const BANNED = [/crypto/i, /mining/i, /airdrop/i, /\bunlock/i, /seamless/i, /supercharge/i, /revolution/i, /in today/i, /placeholder/i, /\bTO[D]O\b/, /\bFIX[M]E\b/, /coming soon/i, /for\s+now/i, /x402/i, /—/];

const textOf = (slug: string): string => {
  const p = postBySlug(slug)!;
  return [p.title, p.description, p.summary, ...blocksOf(p).flatMap((b) => (b.t === "code" ? [] : b.t === "ul" || b.t === "ol" ? b.items : b.t === "table" ? [...b.head, ...b.rows.flat()] : [b.text]))].join("\n");
};

describe("blog", () => {
  test("there are 20 posts with unique slugs", () => {
    expect(posts.length).toBe(20);
    expect(new Set(posts.map((p) => p.slug)).size).toBe(20);
  });
  test("dates are real and not in the future", () => {
    for (const p of posts) {
      expect(p.date).toMatch(/^\d{4}-\d{2}-\d{2}$/);
      expect(p.date <= today).toBe(true);
      if (p.updated) expect(p.updated >= p.date && p.updated <= today).toBe(true);
    }
  });
  test("titles and descriptions fit search results", () => {
    for (const p of posts) {
      expect(p.title.length + TITLE_SUFFIX.length).toBeLessThanOrEqual(MAX_TITLE);
      expect(p.description.length).toBeLessThanOrEqual(MAX_DESCRIPTION);
      expect(p.description.length).toBeGreaterThan(80);
    }
    expect(new Set(posts.map((p) => p.description)).size).toBe(posts.length);
  });
  test("each post is 600 to 1400 words", () => {
    for (const p of posts) {
      const n = wordCount(p);
      expect({ slug: p.slug, ok: n >= 600 && n <= 1400, n }).toEqual({ slug: p.slug, ok: true, n });
    }
  });
  test("each post has sources, related posts that exist, and question or topic headings", () => {
    for (const p of posts) {
      expect(p.sources.length).toBeGreaterThan(1);
      for (const s of p.sources) expect(s.url.startsWith("https://") || s.url.startsWith("/")).toBe(true);
      expect(p.related.length).toBeGreaterThan(0);
      for (const r of p.related) expect(postBySlug(r)).toBeDefined();
      expect(blocksOf(p).filter((b) => b.t === "h2").length).toBeGreaterThanOrEqual(5);
    }
  });
  test("headings are sentence case and ids are unique within a post", () => {
    for (const p of posts) {
      const ids = blocksOf(p).flatMap((b) => (b.t === "h2" || b.t === "h3" ? [b.id] : []));
      expect(new Set(ids).size).toBe(ids.length);
      for (const b of blocksOf(p)) {
        if (b.t !== "h2") continue;
        const words = plain(b.text).split(" ").slice(1);
        const shouting = words.filter((w) => /^[A-Z][a-z]+$/.test(w) && !["Snapfzz", "Ethereum", "EVM", "Safe", "Multicall3", "Uniswap", "Solidity", "Base", "MCP", "ChatGPT", "Codex", "Claude", "Code", "December", "RLP", "SSZ", "ABI", "CREATE2", "Aave"].includes(w));
        expect({ slug: p.slug, heading: b.text, shouting }).toEqual({ slug: p.slug, heading: b.text, shouting: [] });
      }
    }
  });
  test("internal links point at posts or known pages", () => {
    const known = new Set(posts.map((p) => `/blog/${p.slug}`));
    const pages = ["/catalog", "/pricing", "/docs", "/docs/api", "/docs/errors"];
    for (const p of posts) {
      const links = [...JSON.stringify(blocksOf(p)).matchAll(/\]\((\/[^)]*)\)/g)].map((m) => m[1]!).concat(p.sources.filter((s) => s.url.startsWith("/")).map((s) => s.url));
      for (const l of links) expect(known.has(l) || pages.includes(l) || /^\/docs\/(api|errors)\/[\w.-]+$/.test(l)).toBe(true);
    }
  });
  test("no hype, banned words, placeholders or unshipped features", () => {
    for (const p of posts) for (const re of BANNED) expect({ slug: p.slug, re: String(re), hit: re.test(textOf(p.slug)) }).toEqual({ slug: p.slug, re: String(re), hit: false });
  });
});
