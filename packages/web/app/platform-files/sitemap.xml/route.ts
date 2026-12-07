import { platformSitemap, sitemapXml } from "@/lib/seo/robots";

export const dynamic = "force-static";

// sitemap.xml of platform.snapfzz.com: /jackpot only. The middleware rewrites the platform host's /sitemap.xml here.
export function GET(): Response {
  return new Response(sitemapXml(platformSitemap()), { headers: { "content-type": "application/xml; charset=utf-8", "cache-control": "public, max-age=3600" } });
}
