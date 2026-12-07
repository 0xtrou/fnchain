import { robotsFor, robotsText } from "@/lib/seo/robots";

export const dynamic = "force-static";

// robots.txt of platform.snapfzz.com: only /jackpot is public. The middleware rewrites the platform host's
// /robots.txt here.
export function GET(): Response {
  return new Response(robotsText(robotsFor("platform")), { headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "public, max-age=3600" } });
}
