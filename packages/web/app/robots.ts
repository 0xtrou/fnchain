import type { MetadataRoute } from "next";
import { robotsFor } from "@/lib/seo/robots";

// The public site is open to search and AI crawlers. The platform host answers its own robots.txt
// (app/platform-files, through the middleware), which allows only /jackpot.
export default function robots(): MetadataRoute.Robots {
  return robotsFor("site");
}
