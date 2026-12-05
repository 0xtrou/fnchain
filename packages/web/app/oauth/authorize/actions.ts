"use server";

import { redirect } from "next/navigation";
import { backend, sessionToken } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { OAuthParams } from "@/lib/api/types";

export type DecideState = { error?: string };

/** Records the person's choice and sends the browser back to the app with the result. Returns only on error. */
export async function decide(params: OAuthParams, decision: "allow" | "deny", limitCents: number | null): Promise<DecideState> {
  const token = await sessionToken();
  if (!token) redirect("/signin");
  let url: string;
  try {
    url = (await backend().oauthDecide(token, { ...params, decision, daily_limit_usd_cents: limitCents })).redirect_url;
  } catch (e) {
    if (isApiError(e) && e.unauthorized) redirect("/signin");
    return { error: isApiError(e) ? e.message : "Something went wrong. Try again." };
  }
  redirect(url);
}
