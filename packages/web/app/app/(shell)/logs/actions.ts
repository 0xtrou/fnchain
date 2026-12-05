"use server";

import { redirect } from "next/navigation";
import { backend, sessionToken } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { LogList } from "@/lib/api/types";
import { now } from "@/lib/env";
import { parseState, toQuery } from "@/lib/logs";

export type MoreLogs = { ok: true; list: LogList } | { ok: false; message: string };

/** The next page of the table: the same filters (the URL's search string) and the cursor of the last page. */
export async function moreLogs(search: string, cursor: string): Promise<MoreLogs> {
  const token = await sessionToken();
  if (!token) redirect("/signin?next=/app/logs");
  const state = parseState(Object.fromEntries(new URLSearchParams(search)));
  try {
    return { ok: true, list: await backend().logs(token, toQuery(state, now().getTime(), cursor)) };
  } catch (e) {
    if (isApiError(e) && e.unauthorized) redirect("/signin?next=/app/logs");
    return { ok: false, message: isApiError(e) ? e.message : "Something went wrong. Try again." };
  }
}
