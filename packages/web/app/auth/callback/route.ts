import { NextResponse, type NextRequest } from "next/server";
import { backend } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import { sessionCookie } from "@/lib/api/session";
import { safeNext } from "@/lib/safe-next";

export async function GET(req: NextRequest) {
  const token = req.nextUrl.searchParams.get("token");
  const next = safeNext(req.nextUrl.searchParams.get("next"));
  // The sign-in page shows a fixed text for this key. Nothing from the query string
  // or the backend is echoed there, so a link cannot put its own words on the page.
  const fail = (key: "invalid_link" | "failed") => {
    const url = new URL("/signin", req.url);
    url.searchParams.set("error", key);
    return NextResponse.redirect(url);
  };
  if (!token || token.length > 200) return fail("invalid_link");
  try {
    const res = await backend().verify({ token });
    const out = NextResponse.redirect(new URL(next, req.url));
    out.cookies.set(sessionCookie(res.session_token, res.expires_at));
    return out;
  } catch (e) {
    return fail(isApiError(e) ? "invalid_link" : "failed");
  }
}
