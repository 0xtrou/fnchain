// robots.txt and the sitemap differ by host (DEC-037): the site is open to search and AI crawlers; the platform host
// only shows /jackpot. The sitemap lists every indexable page and no page that says noindex.
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { posts } from "../lib/blog";
import { catalog } from "../lib/config";
import { isLiveId } from "../lib/catalog-stats";
import { errorDocs } from "../lib/errors-docs";
import { legalDocs } from "../lib/legal";
import { PAGE_UPDATED, PLATFORM_PATHS } from "../lib/seo/dates";
import { AI_CRAWLERS, PRIVATE_PATHS, platformSitemap, robotsFor, robotsText, sitemapXml } from "../lib/seo/robots";
import { siteSitemap } from "../lib/seo/sitemap";
import { BILLING_ENABLED, PLATFORM_URL, SITE_URL } from "../lib/site";

type Rule = { userAgent?: string | string[]; allow?: string | string[]; disallow?: string | string[] };
const rulesOf = (kind: "site" | "platform"): Rule[] => {
  const r = robotsFor(kind).rules;
  return Array.isArray(r) ? r : [r];
};
const list = (v: string | string[] | undefined): string[] => (v === undefined ? [] : Array.isArray(v) ? v : [v]);

describe("robots.txt on the site", () => {
  test("allows every public page to every crawler and closes the signed-in areas", () => {
    const rules = rulesOf("site");
    expect(rules).toHaveLength(2);
    for (const r of rules) {
      expect(list(r.allow)).toEqual(["/"]);
      expect(list(r.disallow)).toEqual(PRIVATE_PATHS);
    }
  });

  test("names GPTBot, ClaudeBot and PerplexityBot and never disallows them from the marketing pages", () => {
    const group = rulesOf("site").find((r) => list(r.userAgent).includes("GPTBot"))!;
    for (const bot of ["GPTBot", "OAI-SearchBot", "ChatGPT-User", "ClaudeBot", "Claude-SearchBot", "Claude-User", "PerplexityBot", "Perplexity-User", "Google-Extended", "Applebot-Extended"]) {
      expect(list(group.userAgent)).toContain(bot);
    }
    expect(AI_CRAWLERS).toHaveLength(10);
    for (const r of rulesOf("site")) {
      for (const d of list(r.disallow)) {
        for (const p of Object.keys(PAGE_UPDATED).filter((x) => !PLATFORM_PATHS.includes(x))) expect({ d, p, blocked: p === d || (d !== "/" && p.startsWith(`${d}/`)) }).toEqual({ d, p, blocked: false });
      }
    }
  });

  test("points at the site's own sitemap", () => {
    expect(robotsFor("site").sitemap).toBe(`${SITE_URL}/sitemap.xml`);
    expect(robotsFor("site").host).toBe(SITE_URL);
  });
});

describe("robots.txt on the platform host", () => {
  test("allows only /jackpot, for search and AI crawlers alike", () => {
    for (const r of rulesOf("platform")) {
      expect(list(r.allow)).toEqual(["/jackpot"]);
      expect(list(r.disallow)).toEqual(["/"]);
    }
    expect(robotsFor("platform").sitemap).toBe(`${PLATFORM_URL}/sitemap.xml`);
  });

  test("prints as robots.txt with the platform sitemap", () => {
    const t = robotsText(robotsFor("platform"));
    expect(t).toContain("User-Agent: *\nAllow: /jackpot\nDisallow: /\n");
    expect(t).toContain("User-Agent: GPTBot\nUser-Agent: OAI-SearchBot");
    expect(t).toContain(`Sitemap: ${PLATFORM_URL}/sitemap.xml`);
    expect(t.endsWith("\n")).toBe(true);
  });

  test("the site's robots.txt prints every private path as Disallow and the sitemap", () => {
    const t = robotsText(robotsFor("site"));
    for (const p of PRIVATE_PATHS) expect(t).toContain(`Disallow: ${p}\n`);
    expect(t).toContain(`Sitemap: ${SITE_URL}/sitemap.xml`);
  });

  test("the middleware rewrites the platform host's robots.txt and sitemap.xml to its own files, and leaves the site's static", () => {
    const src = readFileSync(path.join(import.meta.dir, "../middleware.ts"), "utf8");
    expect(src).toContain('new Set(["/robots.txt", "/sitemap.xml"])');
    expect(src).toContain("host === webHost && HOST_FILES.has(path)");
    expect(src).toContain("`/platform-files${path}`");
    for (const f of ["robots.txt", "sitemap.xml"]) expect(existsSync(path.join(import.meta.dir, "../app/platform-files", f, "route.ts"))).toBe(true);
    // The site's files do not read the request, so they are built once (MEM-056).
    for (const f of ["robots.ts", "sitemap.ts"]) expect(readFileSync(path.join(import.meta.dir, "../app", f), "utf8")).not.toContain("headers(");
  });
});

describe("sitemap", () => {
  const site = siteSitemap();
  const urls = site.map((e) => e.url);

  test("lists every dated public page of the site once, and none of the platform pages", () => {
    // /pricing is listed only with billing on (ADR-054).
    const listed = Object.keys(PAGE_UPDATED).filter((x) => !PLATFORM_PATHS.includes(x) && (BILLING_ENABLED || x !== "/pricing"));
    for (const p of listed) expect(urls).toContain(`${SITE_URL}${p === "/" ? "" : p}`);
    expect(urls.includes(`${SITE_URL}/pricing`)).toBe(BILLING_ENABLED);
    expect(new Set(urls).size).toBe(urls.length);
    expect(urls.some((u) => new URL(u).pathname.startsWith("/jackpot"))).toBe(false);
  });

  test("lists every post, every live or local API, every chain page and every error code", () => {
    for (const p of posts) expect(urls).toContain(`${SITE_URL}/blog/${p.slug}`);
    for (const a of catalog) expect({ id: a.id, listed: urls.includes(`${SITE_URL}/docs/api/${a.id}`) }).toEqual({ id: a.id, listed: isLiveId(a.id) || a.local !== undefined });
    for (const c of ["evm", "solana", "ton", "sui", "bitcoin", "multi"]) expect(urls).toContain(`${SITE_URL}/docs/api/${c}`);
    for (const e of errorDocs) expect(urls).toContain(`${SITE_URL}/docs/errors/${e.code}`);
  });

  test("lists no noindex page: legal pages, planned APIs, app pages", () => {
    for (const d of Object.keys(legalDocs)) expect(urls).not.toContain(`${SITE_URL}/legal/${d}`);
    for (const a of catalog.filter((x) => !isLiveId(x.id) && !x.local)) expect(urls).not.toContain(`${SITE_URL}/docs/api/${a.id}`);
    for (const p of PRIVATE_PATHS) expect(urls.some((u) => new URL(u).pathname.startsWith(`${p}/`) || new URL(u).pathname === p)).toBe(false);
    expect(urls.every((u) => u.startsWith(`${SITE_URL}`))).toBe(true);
  });

  test("every entry has an ISO lastModified that is not in the future", () => {
    const today = new Date().toISOString().slice(0, 10);
    for (const e of site) {
      expect({ url: e.url, ok: /^\d{4}-\d{2}-\d{2}$/.test(String(e.lastModified)) }).toEqual({ url: e.url, ok: true });
      expect(String(e.lastModified) <= today).toBe(true);
    }
  });

  test("every fixed URL is a page of the app", () => {
    for (const p of Object.keys(PAGE_UPDATED)) {
      const dir = p === "/" ? "" : p.slice(1);
      expect({ p, exists: existsSync(path.join(import.meta.dir, "../app/(marketing)", dir, "page.tsx")) }).toEqual({ p, exists: true });
    }
  });

  test("the platform host lists /jackpot and nothing else, and nothing with billing off", () => {
    const p = platformSitemap();
    expect(p.map((e) => e.url)).toEqual(BILLING_ENABLED ? [`${PLATFORM_URL}/jackpot`] : []);
    const x = sitemapXml(p);
    expect(x.startsWith('<?xml version="1.0" encoding="UTF-8"?>')).toBe(true);
    if (!BILLING_ENABLED) return;
    expect(String(p[0]!.lastModified)).toBe(PAGE_UPDATED["/jackpot"]!);
    expect(x).toContain(`<loc>${PLATFORM_URL}/jackpot</loc><lastmod>${PAGE_UPDATED["/jackpot"]}</lastmod>`);
  });
});
