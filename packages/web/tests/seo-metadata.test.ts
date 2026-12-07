// Every public page has a unique title, a 140 to 160 character description, a canonical URL on its own host, and
// Open Graph and Twitter data. The words come from lib/seo/pages.ts; these tests keep them within what search
// results show and within the copy rules (no hype words, no unfinished markers).
import { describe, expect, test } from "bun:test";
import { posts } from "../lib/blog";
import { catalog } from "../lib/config";
import { isLiveId } from "../lib/catalog-stats";
import { errorDocs } from "../lib/errors-docs";
import { PAGE_UPDATED, PLATFORM_PATHS } from "../lib/seo/dates";
import { MAX_DESCRIPTION, MAX_TITLE, MIN_DESCRIPTION, TITLE_SUFFIX, privateMetadata } from "../lib/seo/metadata";
import { apiDescription, chainDescription, errorDescription, metaFor, seoPage, seoPages } from "../lib/seo/pages";
import { PLATFORM_URL, SITE_URL, TWITTER_SITE } from "../lib/site";

// The same list the blog test uses, plus the markers the release gate rejects.
const BANNED = [/crypto/i, /mining/i, /airdrop/i, /\bunlock/i, /seamless/i, /supercharge/i, /revolution/i, /in today/i, /placeholder/i, /\bTO[D]O\b/, /\bFIX[M]E\b/, /coming soon/i, /for\s+now/i, /x402/i, /—/, /!/, /game.?chang/i, /next.?gen/i];

const clean = (text: string) => {
  for (const re of BANNED) expect({ re: String(re), hit: re.test(text), text }).toEqual({ re: String(re), hit: false, text });
};

describe("fixed pages", () => {
  const pages = seoPages();

  test("every dated page has an entry and every entry has a date", () => {
    expect(pages.map((p) => p.path).sort()).toEqual(Object.keys(PAGE_UPDATED).sort());
    for (const p of pages) expect(p.updated).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });

  test("titles fit a search result and are unique", () => {
    const titles = pages.map((p) => (p.path === "/" ? p.title : `${p.title}${TITLE_SUFFIX}`));
    for (const t of titles) expect(t.length).toBeLessThanOrEqual(MAX_TITLE);
    expect(new Set(titles).size).toBe(titles.length);
  });

  test("descriptions are 140 to 160 characters and unique", () => {
    for (const p of pages) {
      expect({ path: p.path, ok: p.description.length >= MIN_DESCRIPTION && p.description.length <= MAX_DESCRIPTION, n: p.description.length }).toEqual({ path: p.path, ok: true, n: p.description.length });
    }
    expect(new Set(pages.map((p) => p.description)).size).toBe(pages.length);
  });

  test("every page has a short summary that names Snapfzz and follows the copy rules", () => {
    for (const p of pages) {
      expect(p.summary).toContain("Snapfzz");
      expect(p.summary.length).toBeLessThanOrEqual(330);
      clean(p.summary);
      clean(p.description);
    }
  });

  test("the metadata has a canonical URL, Open Graph and Twitter data on the page's host", () => {
    for (const p of pages) {
      const m = metaFor(p.path, p.path === "/" ? { absoluteTitle: true } : {});
      const origin = PLATFORM_PATHS.includes(p.path) ? PLATFORM_URL : SITE_URL;
      const url = `${origin}${p.path === "/" ? "/" : p.path}`;
      expect(m.alternates?.canonical).toBe(url);
      expect(m.robots).toBeUndefined();
      const og = m.openGraph as { type: string; url: string; siteName: string; locale: string; title: string; description: string };
      expect({ type: og.type, url: og.url, siteName: og.siteName, locale: og.locale }).toEqual({ type: "website", url, siteName: "Snapfzz", locale: "en_US" });
      expect(og.description).toBe(p.description);
      const tw = m.twitter as { card: string; site: string; title: string };
      expect({ card: tw.card, site: tw.site }).toEqual({ card: "summary_large_image", site: TWITTER_SITE });
      expect(tw.title).toBe(og.title);
    }
  });

  test("only /jackpot is on the platform host, and it sets that host as its metadata base", () => {
    expect(PLATFORM_PATHS).toEqual(["/jackpot"]);
    expect(String(metaFor("/jackpot").metadataBase)).toBe(`${PLATFORM_URL}/`);
    expect(metaFor("/pricing").metadataBase).toBeUndefined();
  });

  test("the jackpot summary names both pots and the prize range from the config", () => {
    const s = seoPage("/jackpot").summary;
    expect(s).toContain("50 to 1,000 credits");
    expect(s).toContain("50,000");
  });

  test("the pricing description names the plan prices from the config", () => {
    const d = seoPage("/pricing").description;
    expect(d).toContain("LITE $29");
    expect(d).toContain("PRO $149");
  });
});

describe("generated pages", () => {
  test("every API page that can be indexed has a description of 140 to 160 characters", () => {
    const seen = new Set<string>();
    for (const a of catalog) {
      const live = isLiveId(a.id);
      if (!live && !a.local) continue;
      const d = apiDescription(a, live);
      expect({ id: a.id, ok: d.length >= MIN_DESCRIPTION && d.length <= MAX_DESCRIPTION, n: d.length }).toEqual({ id: a.id, ok: true, n: d.length });
      clean(d);
      expect(seen.has(d)).toBe(false);
      seen.add(d);
    }
    expect(seen.size).toBeGreaterThan(30);
  });

  test("every chain page has a description of 140 to 160 characters", () => {
    for (const name of ["EVM", "Solana", "TON", "Sui", "Bitcoin", "Multi-chain"]) {
      const d = chainDescription(name, 3, 4);
      expect(d.length).toBeGreaterThanOrEqual(MIN_DESCRIPTION);
      expect(d.length).toBeLessThanOrEqual(MAX_DESCRIPTION);
    }
  });

  test("every error page has a description of 140 to 160 characters", () => {
    for (const e of errorDocs) {
      const d = errorDescription(e);
      expect({ code: e.code, ok: d.length >= MIN_DESCRIPTION && d.length <= MAX_DESCRIPTION, n: d.length }).toEqual({ code: e.code, ok: true, n: d.length });
    }
  });

  test("blog post descriptions fit a search result", () => {
    for (const p of posts) {
      expect({ slug: p.slug, ok: p.description.length >= MIN_DESCRIPTION && p.description.length <= MAX_DESCRIPTION, n: p.description.length }).toEqual({ slug: p.slug, ok: true, n: p.description.length });
    }
  });
});

describe("private pages", () => {
  test("stay out of search results, have no canonical and use the platform host", () => {
    const m = privateMetadata("Sign in");
    expect(m.robots).toEqual({ index: false, follow: false });
    expect(m.alternates?.canonical).toBeNull();
    expect(String(m.metadataBase)).toBe(`${PLATFORM_URL}/`);
    expect(m.title).toBe("Sign in");
  });

  test("the console and account layouts use it, and every sign-in and payment page does too", async () => {
    const { readFileSync } = await import("node:fs");
    const path = await import("node:path");
    const app = path.join(import.meta.dir, "../app");
    for (const f of ["app/layout.tsx", "account/layout.tsx", "signin/page.tsx", "pay/[token]/page.tsx", "mock/checkout/[order]/page.tsx", "oauth/authorize/page.tsx", "device/page.tsx"]) {
      expect({ f, uses: readFileSync(path.join(app, f), "utf8").includes("privateMetadata(") }).toEqual({ f, uses: true });
    }
  });

  test("the root layout names no canonical, so no page inherits the home page's", async () => {
    const { readFileSync } = await import("node:fs");
    const path = await import("node:path");
    expect(readFileSync(path.join(import.meta.dir, "../app/layout.tsx"), "utf8")).not.toContain("canonical");
  });
});
