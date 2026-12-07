"use server";

import { backend, sessionToken } from "@/lib/api";
import { clientIpHeaders } from "@/lib/api/client-ip";
import { isApiError } from "@/lib/api/errors";
import type { JackpotSpin, JackpotStatus } from "@/lib/api/types";

export type SpinResult = { ok: true; data: JackpotSpin } | { ok: false; code: string; message: string; signIn?: boolean };

/** Spin the free jackpot as the signed-in person (the human pot). Errors keep their code so the page can react. */
export async function spinJackpot(): Promise<SpinResult> {
  const token = await sessionToken();
  if (!token) return { ok: false, code: "invalid_session", message: "Sign in to spin.", signIn: true };
  try {
    return { ok: true, data: await backend().jackpotSpin(token, await clientIpHeaders()) };
  } catch (e) {
    if (isApiError(e)) return { ok: false, code: e.code, message: e.message, signIn: e.unauthorized };
    return { ok: false, code: "internal", message: "Something went wrong. Try again." };
  }
}

/** The pots, recent wins and the caller's limits, for the live refresh. Null when the service cannot be reached. */
export async function jackpotStatus(): Promise<JackpotStatus | null> {
  try {
    return await backend().jackpot(await sessionToken());
  } catch {
    return null;
  }
}
