import type { MetadataRoute } from "next";
import { siteSitemap } from "@/lib/seo/sitemap";

export const dynamic = "force-static";

// The platform host lists /jackpot in its own sitemap (app/platform-files).
export default function sitemap(): MetadataRoute.Sitemap {
  return siteSitemap();
}
