import { NextResponse, type NextRequest } from "next/server";
import { origin } from "@/lib/env";
import { LINK_BROWSER_COOKIE, linkBrowserCookie, newLinkBrowser } from "@/lib/api/session";
import { safeNext } from "@/lib/safe-next";
import { turnstileToken } from "@/lib/turnstile";

const PROVIDERS = new Set(["google", "apple", "x"]);

/** SHA-256 hex, the same digest the auth Worker stores for a binding. */
async function sha256Hex(s: string): Promise<string> {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  return Array.from(new Uint8Array(d), (b) => b.toString(16).padStart(2, "0")).join("");
}

/**
 * Starts social sign-in from this browser (DEC-049): keeps the sign-in binding in its cookie
 * and hands only the binding's hash to the auth Worker, so the one-time link the provider's
 * answer produces works only here. The Turnstile token (single use) goes along; the Worker
 * checks it before it stores anything.
 */
async function start(req: NextRequest, provider: string, next: string, turnstile: string | undefined) {
  if (!PROVIDERS.has(provider)) return NextResponse.redirect(new URL("/signin", req.url), 303);
  const browser = req.cookies.get(LINK_BROWSER_COOKIE)?.value ?? newLinkBrowser();
  const go = new URL(`${origin("FNCHAIN_AUTH_ORIGIN")}/v1/auth/social/${provider}/start`);
  go.searchParams.set("next", next);
  go.searchParams.set("browser", await sha256Hex(browser));
  if (turnstile) go.searchParams.set("turnstile", turnstile);
  const out = NextResponse.redirect(go, 303);
  out.cookies.set(linkBrowserCookie(browser));
  return out;
}

/**
 * Only our own pages may POST to start a social sign-in.
 * `/signin` sends `Referrer-Policy: no-referrer`, so browsers send `Origin: null` with
 * `Sec-Fetch-Site: same-origin` on same-origin form submits; accept `"null"` only with that signal,
 * and reject malformed origins with 403 instead of throwing.
 */
function sameOrigin(req: NextRequest): boolean {
  const site = req.headers.get("sec-fetch-site");
  if (site && site !== "same-origin") return false;
  const from = req.headers.get("origin");
  if (!from) return true;
  if (from === "null") return site === "same-origin";
  try {
    return new URL(from).host === (req.headers.get("host") ?? "").toLowerCase();
  } catch {
    return false;
  }
}

/** The sign-in page's buttons: a form POST with the Turnstile token. */
export async function POST(req: NextRequest, { params }: { params: Promise<{ provider: string }> }) {
  const { provider } = await params;
  if (!sameOrigin(req)) return new NextResponse("Forbidden", { status: 403 });
  const form = await req.formData().catch(() => null);
  const next = safeNext(String(form?.get("next") ?? req.nextUrl.searchParams.get("next") ?? ""));
  return start(req, provider, next, form ? turnstileToken(form) : undefined);
}

/** A plain link carries no token, so the Worker sends it back to the sign-in page with a message. */
export async function GET(req: NextRequest, { params }: { params: Promise<{ provider: string }> }) {
  const { provider } = await params;
  return start(req, provider, safeNext(req.nextUrl.searchParams.get("next")), undefined);
}
