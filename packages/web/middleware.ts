import { getCloudflareContext } from "@opennextjs/cloudflare";
import { NextResponse, type NextFetchEvent, type NextRequest } from "next/server";
import { forwardIngest, isIngestPath, posthogHost } from "./lib/analytics/proxy";
import { SESSION_COOKIE, SIGNED_IN_HINT_COOKIE, signedInHintCookie } from "./lib/api/session";
import { env } from "./lib/env";
import { guardRequest, type GuardDeps, type SecurityBindings } from "./lib/security/edge";
import type { CfLike } from "./lib/security/fingerprint";

// Two hosts, one app (DEC-037):
// - FNCHAIN_SITE_ORIGIN (the deployment's site host) serves the public site: landing, pricing, catalog, docs, blog;
// - FNCHAIN_WEB_ORIGIN (the deployment's console host) serves the signed-in product and everything around
//   sign-in and payment.
// A page asked for on the wrong host gets a 301 to the same path on the right one, and www goes to the site.
// Dev leaves FNCHAIN_SITE_ORIGIN unset, so one host serves everything.
// Env is read per request: on Cloudflare, process.env is filled in when a request arrives.

// /jackpot is public but spins with the session cookie, so it lives on the product host.
const APP_PREFIXES = ["/app", "/account", "/signin", "/auth", "/oauth", "/device", "/pay", "/mock", "/jackpot", "/platform-files"];

// Files the platform host answers for itself instead of redirecting to the site: its robots.txt and sitemap
// allow only /jackpot. The site keeps the static ones (app/robots.ts, app/sitemap.ts), so a monitor on them stays light (MEM-056).
const HOST_FILES = new Set(["/robots.txt", "/sitemap.xml"]);

const isAppPath = (path: string) => APP_PREFIXES.some((p) => path === p || path.startsWith(`${p}/`));
const hostOf = (origin: string | undefined) => {
  try {
    return origin ? new URL(origin).host.toLowerCase() : "";
  } catch {
    return "";
  }
};

/** The guard's bindings on Cloudflare. In `next dev` there is no Worker context: the guard still refuses
 *  severe signatures and has no bans (fails open). */
function guardDeps(event: NextFetchEvent): GuardDeps {
  const fallback: GuardDeps = { env: {}, cf: undefined, waitUntil: (p) => event.waitUntil(p) };
  if (process.env.NODE_ENV !== "production") return fallback;
  try {
    const c = getCloudflareContext();
    // CloudflareEnv has no entries for our own bindings; SecurityBindings names the three the guard reads.
    const env = c.env as unknown as SecurityBindings;
    return { env, cf: c.cf as CfLike | undefined, waitUntil: (p) => c.ctx.waitUntil(p) };
  } catch {
    return fallback;
  }
}

export async function middleware(req: NextRequest, event: NextFetchEvent) {
  // First: the edge guard (ADR-033).
  const refused = await guardRequest(req, guardDeps(event));
  if (refused) return refused;
  const path = req.nextUrl.pathname;
  // Product analytics through our own path on each host (ADR-050). Off without a project key.
  if (isIngestPath(path)) {
    // Read by name, at run time: a literal `process.env.NEXT_PUBLIC_…` would be frozen at build.
    if (!env("NEXT_PUBLIC_POSTHOG_KEY")) return new NextResponse(null, { status: 404 });
    return forwardIngest(req, posthogHost(env("NEXT_PUBLIC_POSTHOG_HOST")));
  }
  // next.config turns off Next's trailing-slash redirect so `/ingest/e/` reaches the proxy as sent;
  // every other path keeps the redirect to its form without the slash.
  if (path.length > 1 && path.endsWith("/")) {
    // A plain URL: NextURL would format the path with the slash again.
    const url = new URL(req.url);
    url.pathname = path.replace(/\/+$/, "") || "/";
    return NextResponse.redirect(url, 308);
  }
  const host = (req.headers.get("host") ?? "").toLowerCase();
  const site = process.env.FNCHAIN_SITE_ORIGIN;
  const web = process.env.FNCHAIN_WEB_ORIGIN;
  const siteHost = hostOf(site);
  const webHost = hostOf(web);
  if (site && web && siteHost && webHost) {
    const move = (origin: string) => NextResponse.redirect(new URL(path + req.nextUrl.search, origin), 301);
    if (host === `www.${siteHost}`) return move(isAppPath(path) ? web : site);
    if (host === siteHost && isAppPath(path)) return move(web);
    if (host === webHost && path === "/") return NextResponse.redirect(new URL("/app", web), 302);
    if (host === webHost && HOST_FILES.has(path)) return NextResponse.rewrite(new URL(`/platform-files${path}`, req.url));
    if (host === webHost && !isAppPath(path)) return move(site);
  }
  // Cheap gate: no session cookie, no /app. The pages and Workers still check the token itself.
  const gated = ["/app", "/account"].some((p) => path === p || path.startsWith(`${p}/`));
  if (gated && !req.cookies.has(SESSION_COOKIE)) {
    const url = req.nextUrl.clone();
    url.pathname = "/signin";
    url.search = `?next=${encodeURIComponent(path + req.nextUrl.search)}`;
    return NextResponse.redirect(url);
  }
  const res = NextResponse.next();
  // The signed-in hint for prerendered pages (MEM-059): a readable "1" kept in step with the session cookie.
  const hasSession = req.cookies.has(SESSION_COOKIE);
  const hasHint = req.cookies.has(SIGNED_IN_HINT_COOKIE);
  if (hasSession && !hasHint) res.cookies.set(signedInHintCookie());
  else if (!hasSession && hasHint) res.cookies.delete(SIGNED_IN_HINT_COOKIE);
  return res;
}

// Every page, so the host rules cover them all; build files, brand assets and share images (public/og, served
// on both hosts) skip the middleware. On Cloudflare, static assets never reach the Worker at all.
export const config = { matcher: ["/((?!_next/static|_next/image|brand/|og/|favicon).*)"] };
