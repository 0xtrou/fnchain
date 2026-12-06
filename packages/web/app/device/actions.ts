"use server";

import { redirect } from "next/navigation";
import { backend, sessionToken } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";

export type DeviceState = { error?: string; status?: "allowed" | "denied" };

/** Allow or deny a device sign-in. The CLI that shows this code then finishes by itself. */
export async function decideDevice(code: string, decision: "allow" | "deny", limitCents: number | null): Promise<DeviceState> {
  const token = await sessionToken();
  if (!token) redirect(`/signin?next=${encodeURIComponent(`/device?code=${code}`)}`);
  try {
    const r = await backend().deviceDecide(token, { code, decision, daily_limit_usd_cents: limitCents });
    return { status: r.status };
  } catch (e) {
    if (isApiError(e) && e.unauthorized) redirect(`/signin?next=${encodeURIComponent(`/device?code=${code}`)}`);
    return { error: isApiError(e) ? e.message : "Something went wrong. Try again." };
  }
}
