import { NextResponse, type NextRequest } from "next/server";
import { SESSION_COOKIE } from "./lib/api/session";

// Cheap gate: no session cookie, no /app. The pages and Workers still check the token itself.
export function middleware(req: NextRequest) {
  if (!req.cookies.has(SESSION_COOKIE)) {
    const url = req.nextUrl.clone();
    url.pathname = "/signin";
    url.search = `?next=${encodeURIComponent(req.nextUrl.pathname + req.nextUrl.search)}`;
    return NextResponse.redirect(url);
  }
  return NextResponse.next();
}

export const config = { matcher: ["/app/:path*", "/account/:path*"] };
