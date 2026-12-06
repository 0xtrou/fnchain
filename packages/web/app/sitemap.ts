import type { MetadataRoute } from "next";
import apisJson from "@snapfzz-api/catalog/apis.json";
import { isLiveId } from "@/lib/catalog-stats";
import { posts } from "@/lib/blog";
import { errorDocs } from "@/lib/errors-docs";
import { SITE_URL } from "@/lib/site";
import { LAUNCH_DATE, PAGE_UPDATED } from "@/lib/seo/dates";

export const dynamic = "force-static";

type Versioned = { id: string; versions?: { released_at: string }[] };

// Public, indexable pages only. Legal pages (placeholder text), planned API pages and app pages are left out.
export default function sitemap(): MetadataRoute.Sitemap {
  const fixed = Object.entries(PAGE_UPDATED).map(([path, day]) => ({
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
  const apis = (apisJson.apis as Versioned[])
    .filter((a) => isLiveId(a.id))
    .map((a) => ({
      url: `${SITE_URL}/docs/api/${a.id}`,
      lastModified: (a.versions ?? []).map((v) => v.released_at).sort().at(-1) ?? LAUNCH_DATE,
      changeFrequency: "monthly" as const,
      priority: 0.7,
    }));
  const errors = errorDocs.map((e) => ({
    url: `${SITE_URL}/docs/errors/${e.code}`,
    lastModified: LAUNCH_DATE,
    changeFrequency: "monthly" as const,
    priority: 0.4,
  }));
  return [...fixed, ...apis, ...blog, ...errors];
}
