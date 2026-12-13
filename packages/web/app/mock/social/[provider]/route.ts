import { NextResponse, type NextRequest } from "next/server";
import { backend } from "@/lib/api";
import { isMock } from "@/lib/env";
import { LINK_BROWSER_COOKIE, linkBrowserCookie, newLinkBrowser } from "@/lib/api/session";
import { safeNext } from "@/lib/safe-next";

// Mock stand-in for the auth Worker's social start: signs in as a demo person through a one-time link,
// the same way the real callback lands on /auth/callback.
async function signIn(req: NextRequest, { params }: { params: Promise<{ provider: string }> }) {
  if (!isMock()) return new NextResponse("Not found", { status: 404 });
  const { provider } = await params;
  const next = safeNext(req.nextUrl.searchParams.get("next"));
  const browser = req.cookies.get(LINK_BROWSER_COOKIE)?.value ?? newLinkBrowser();
  const res = await backend().magicLink({ email: `demo+${provider.replace(/[^a-z]/g, "")}@mail.localhost`, next, browser });
  const out = NextResponse.redirect(new URL(res.dev_link ?? "/signin", req.url));
  out.cookies.set(linkBrowserCookie(browser));
  return out;
}

export const GET = signIn;
/** The sign-in buttons post a form (with the Turnstile token the mock ignores). */
export async function POST(req: NextRequest, ctx: { params: Promise<{ provider: string }> }) {
  return signIn(req, ctx);
}
