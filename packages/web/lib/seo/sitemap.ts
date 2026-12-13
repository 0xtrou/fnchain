import type { MetadataRoute } from "next";
import { isLiveId } from "../catalog-stats";
import { catalog } from "../config";
import { posts } from "../blog";
import { pagedChains } from "../reference-chains";
import { errorDocs } from "../errors-docs";
import { BILLING_ENABLED, SITE_URL } from "../site";
import { LAUNCH_DATE, PAGE_UPDATED, PLATFORM_PATHS } from "./dates";
import { apiDates } from "./pages";

// Public, indexable pages only. Legal pages (placeholder text), planned API pages and app pages are left out.
// Each host lists its own pages: the platform host only has /jackpot.
export function siteSitemap(): MetadataRoute.Sitemap {
  const fixed = Object.entries(PAGE_UPDATED)
    .filter(([path]) => !PLATFORM_PATHS.includes(path))
    // Pricing answers 404 while billing is off (ADR-054).
    .filter(([path]) => BILLING_ENABLED || path !== "/pricing")
    .map(([path, day]) => ({
      url: `${SITE_URL}${path === "/" ? "" : path}`,
      lastModified: day,
      changeFrequency: "weekly" as const,
      priority: path === "/" ? 1 : 0.8,
    }));
  const blog = posts.map((p) => ({
    url: `${SITE_URL}/blog/${p.slug}`,
    lastModified: p.updated ?? p.date,
    changeFrequency: "monthly" as const,
    priority: 0.6,
  }));
  const chains = pagedChains().map((c) => ({
    url: `${SITE_URL}/docs/api/${c}`,
    lastModified: PAGE_UPDATED["/docs/api"],
    changeFrequency: "weekly" as const,
    priority: 0.7,
  }));
  const apis = catalog
    .filter((a) => isLiveId(a.id) || a.local)
    .map((a) => ({
      url: `${SITE_URL}/docs/api/${a.id}`,
      lastModified: apiDates(a.id).modified,
      changeFrequency: "monthly" as const,
      priority: 0.7,
    }));
  const errors = errorDocs.map((e) => ({
    url: `${SITE_URL}/docs/errors/${e.code}`,
    lastModified: LAUNCH_DATE,
    changeFrequency: "monthly" as const,
    priority: 0.4,
  }));
  return [...fixed, ...chains, ...apis, ...blog, ...errors];
}

