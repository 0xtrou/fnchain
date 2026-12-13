// robots.txt and the sitemap differ by host (DEC-037): the site host is the public site and the console host
// is the signed-in product, where only /jackpot is public. The site's files are static metadata routes
// (app/robots.ts, app/sitemap.ts); the platform host gets its own through the middleware (app/platform-files).
// Pure functions, so tests cover both hosts.
import type { MetadataRoute } from "next";
import { BILLING_ENABLED, PLATFORM_URL, SITE_URL } from "../site";
import { PAGE_UPDATED, PLATFORM_PATHS } from "./dates";

/** Search engines and AI answer engines read the same pages: every public page, nothing signed-in. */
export const AI_CRAWLERS = [
  "GPTBot",
  "OAI-SearchBot",
  "ChatGPT-User",
  "ClaudeBot",
  "Claude-SearchBot",
  "Claude-User",
  "PerplexityBot",
  "Perplexity-User",
  "Google-Extended",
  "Applebot-Extended",
];

/** Signed-in areas, sign-in, payment, the API and non-pages stay closed on the site. */
export const PRIVATE_PATHS = ["/app", "/account", "/api", "/pay", "/oauth", "/auth", "/signin", "/device", "/mock", "/search-index.json"];

export function robotsFor(kind: "site" | "platform"): MetadataRoute.Robots {
  if (kind === "platform") {
    // Longest match wins: /jackpot is allowed, everything else on this host is not.
    const rule = { allow: PLATFORM_PATHS as string[], disallow: "/" };
    return {
      rules: [{ userAgent: "*", ...rule }, { userAgent: AI_CRAWLERS, ...rule }],
      sitemap: `${PLATFORM_URL}/sitemap.xml`,
      host: PLATFORM_URL,
    };
  }
  const rule = { allow: "/", disallow: PRIVATE_PATHS };
  return {
    rules: [{ userAgent: "*", ...rule }, { userAgent: AI_CRAWLERS, ...rule }],
    sitemap: `${SITE_URL}/sitemap.xml`,
    host: SITE_URL,
  };
}

/** The public pages of the platform host. */
export function platformSitemap(): MetadataRoute.Sitemap {
  // The platform host's only public page is /jackpot, which answers 404 while billing is off (ADR-054).
  return (BILLING_ENABLED ? PLATFORM_PATHS : []).map((path) => ({
    url: `${PLATFORM_URL}${path}`,
    lastModified: PAGE_UPDATED[path],
    changeFrequency: "daily" as const,
    priority: 0.5,
  }));
}

const list = (v: string | string[] | undefined): string[] => (v === undefined ? [] : Array.isArray(v) ? v : [v]);

/** robots.txt as text, the way Next prints a robots metadata route. */
export function robotsText(r: MetadataRoute.Robots): string {
  const rules = Array.isArray(r.rules) ? r.rules : [r.rules];
  const groups = rules.map((rule) =>
    [
      ...list(rule.userAgent).map((u) => `User-Agent: ${u}`),
      ...list(rule.allow).map((a) => `Allow: ${a}`),
      ...list(rule.disallow).map((d) => `Disallow: ${d}`),
    ].join("\n"),
  );
  const tail = [...list(r.sitemap).map((x) => `Sitemap: ${x}`), ...(r.host ? [`Host: ${r.host}`] : [])];
  return `${[...groups, ...(tail.length ? [tail.join("\n")] : [])].join("\n\n")}\n`;
}

const xml = (v: string): string => v.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** A sitemap as XML, the way Next prints a sitemap metadata route. */
export function sitemapXml(entries: MetadataRoute.Sitemap): string {
  const urls = entries.map(
    (e) =>
      `<url><loc>${xml(e.url)}</loc>${e.lastModified ? `<lastmod>${xml(String(e.lastModified))}</lastmod>` : ""}${e.changeFrequency ? `<changefreq>${e.changeFrequency}</changefreq>` : ""}${e.priority !== undefined ? `<priority>${e.priority}</priority>` : ""}</url>`,
  );
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join("\n")}\n</urlset>\n`;
}
