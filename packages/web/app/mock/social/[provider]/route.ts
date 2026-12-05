import { NextResponse, type NextRequest } from "next/server";
import { backend } from "@/lib/api";
import { isMock } from "@/lib/env";
import { safeNext } from "@/lib/safe-next";

// Mock stand-in for the auth Worker's social start: signs in as a demo person through a one-time link,
// the same way the real callback lands on /auth/callback.
export async function GET(req: NextRequest, { params }: { params: Promise<{ provider: string }> }) {
  if (!isMock()) return new NextResponse("Not found", { status: 404 });
  const { provider } = await params;
  const next = safeNext(req.nextUrl.searchParams.get("next"));
  const res = await backend().magicLink({ email: `demo+${provider.replace(/[^a-z]/g, "")}@snapfzz.dev`, next });
  return NextResponse.redirect(new URL(res.dev_link ?? "/signin", req.url));
}
