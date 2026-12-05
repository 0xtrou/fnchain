import { NextResponse, type NextRequest } from "next/server";
import { origin } from "@/lib/env";
import { LINK_BROWSER_COOKIE, linkBrowserCookie, newLinkBrowser } from "@/lib/api/session";
import { safeNext } from "@/lib/safe-next";

const PROVIDERS = new Set(["google", "apple", "x"]);

/** SHA-256 hex, the same digest the auth Worker stores for a binding. */
async function sha256Hex(s: string): Promise<string> {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  return Array.from(new Uint8Array(d), (b) => b.toString(16).padStart(2, "0")).join("");
}

/**
 * Starts social sign-in from this browser (DEC-049): keeps the sign-in binding in its cookie
 * and hands only the binding's hash to the auth Worker, so the one-time link the provider's
 * answer produces works only here.
 */
export async function GET(req: NextRequest, { params }: { params: Promise<{ provider: string }> }) {
  const { provider } = await params;
  if (!PROVIDERS.has(provider)) return NextResponse.redirect(new URL("/signin", req.url));
  const next = safeNext(req.nextUrl.searchParams.get("next"));
  const browser = req.cookies.get(LINK_BROWSER_COOKIE)?.value ?? newLinkBrowser();
  const start = new URL(`${origin("SNAPFZZ_AUTH_ORIGIN")}/v1/auth/social/${provider}/start`);
  start.searchParams.set("next", next);
  start.searchParams.set("browser", await sha256Hex(browser));
  const out = NextResponse.redirect(start);
  out.cookies.set(linkBrowserCookie(browser));
  return out;
}
