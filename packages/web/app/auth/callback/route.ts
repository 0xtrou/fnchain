import { NextResponse, type NextRequest } from "next/server";
import { backend } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import { LINK_BROWSER_COOKIE, sessionCookie } from "@/lib/api/session";
import { safeNext } from "@/lib/safe-next";

/** Redirects go to the configured web origin when there is one: behind a proxy, or in `next dev`
 * bound to another host name, `req.url` is not the address the person's cookie belongs to. */
function base(req: NextRequest): string {
  return process.env.FNCHAIN_WEB_ORIGIN?.replace(/\/$/, "") || req.url;
}

export async function GET(req: NextRequest) {
  const token = req.nextUrl.searchParams.get("token");
  const next = safeNext(req.nextUrl.searchParams.get("next"));
  // The sign-in page shows a fixed text for this key. Nothing from the query string
  // or the backend is echoed there, so a link cannot put its own words on the page.
  const fail = (key: "invalid_link" | "other_browser" | "failed") => {
    const url = new URL("/signin", base(req));
    url.searchParams.set("error", key);
    return NextResponse.redirect(url);
  };
  if (!token || token.length > 200) return fail("invalid_link");
  try {
    const browser = req.cookies.get(LINK_BROWSER_COOKIE)?.value;
    const res = await backend().verify({ token, browser });
    const to = new URL(next, base(req));
    // A one-off marker for analytics (DEC-073): the page removes it and records a sign-in or sign-up, nothing else.
    to.hash = res.new_account ? "signed_up" : "signed_in";
    const out = NextResponse.redirect(to);
    out.cookies.set(sessionCookie(res.session_token, res.expires_at));
    out.cookies.delete({ name: LINK_BROWSER_COOKIE, path: "/auth" });
    return out;
  } catch (e) {
    if (isApiError(e) && e.code === "identity.magic_link_other_browser") return fail("other_browser");
    return fail(isApiError(e) ? "invalid_link" : "failed");
  }
}
