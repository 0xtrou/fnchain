import { NextResponse } from "next/server";
import { redirect } from "next/navigation";
import { backend, sessionToken } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";

/** Logs export (perk `logs_export`, DEC-066): the read Worker's NDJSON stream, passed on without buffering. */
export async function GET(): Promise<Response> {
  const token = await sessionToken();
  if (!token) redirect("/signin?next=/app/logs");
  try {
    const res = await backend().logsExport(token);
    const headers = new Headers({ "Cache-Control": "no-store" });
    for (const k of ["Content-Type", "Content-Disposition"]) {
      const v = res.headers.get(k);
      if (v) headers.set(k, v);
    }
    return new Response(res.body, { status: 200, headers });
  } catch (e) {
    if (isApiError(e)) return NextResponse.json({ error: { code: e.code, message: e.message } }, { status: e.status });
    return NextResponse.json({ error: { code: "internal", message: "Something went wrong." } }, { status: 500 });
  }
}
