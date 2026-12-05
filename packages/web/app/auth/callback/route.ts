import { NextResponse, type NextRequest } from "next/server";
import { backend } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import { sessionCookie } from "@/lib/api/session";
import { safeNext } from "@/lib/safe-next";

export async function GET(req: NextRequest) {
  const token = req.nextUrl.searchParams.get("token");
  const next = safeNext(req.nextUrl.searchParams.get("next"));
  const fail = (message: string) => {
    const url = new URL("/signin", req.url);
    url.searchParams.set("error", message);
    return NextResponse.redirect(url);
  };
  if (!token) return fail("This sign-in link is not valid. Request a new one.");
  try {
    const res = await backend().verify({ token });
    const out = NextResponse.redirect(new URL(next, req.url));
    out.cookies.set(sessionCookie(res.session_token, res.expires_at));
    return out;
  } catch (e) {
    return fail(isApiError(e) ? e.message : "Could not sign you in. Try again.");
  }
}
