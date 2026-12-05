import { NextResponse, type NextRequest } from "next/server";
import { SESSION_COOKIE } from "./lib/api/session";

// Hosts that answer with a permanent redirect to SNAPFZZ_WEB_ORIGIN, keeping the path (DEC-036).
// Production sets SNAPFZZ_REDIRECT_HOSTS="www.snapfzz.com,platform.snapfzz.com"; dev leaves it empty.
// Read per request: on Cloudflare, process.env is filled in when a request arrives, not at module load.
const redirectHosts = () =>
  (process.env.SNAPFZZ_REDIRECT_HOSTS ?? "")
    .split(",")
    .map((h) => h.trim().toLowerCase())
    .filter(Boolean);

const gated = (path: string) => path === "/app" || path.startsWith("/app/") || path === "/account" || path.startsWith("/account/");

export function middleware(req: NextRequest) {
  const host = (req.headers.get("host") ?? "").toLowerCase();
  const origin = process.env.SNAPFZZ_WEB_ORIGIN;
  if (origin && redirectHosts().includes(host)) {
    const to = new URL(req.nextUrl.pathname + req.nextUrl.search, origin);
    return NextResponse.redirect(to, 301);
  }
  // Cheap gate: no session cookie, no /app. The pages and Workers still check the token itself.
  if (gated(req.nextUrl.pathname) && !req.cookies.has(SESSION_COOKIE)) {
    const url = req.nextUrl.clone();
    url.pathname = "/signin";
    url.search = `?next=${encodeURIComponent(req.nextUrl.pathname + req.nextUrl.search)}`;
    return NextResponse.redirect(url);
  }
  return NextResponse.next();
}

// Every page, so the host redirect covers them all; static build files skip the middleware.
export const config = { matcher: ["/((?!_next/static|_next/image).*)"] };
