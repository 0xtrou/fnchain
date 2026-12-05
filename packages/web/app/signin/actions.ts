"use server";

import { cookies } from "next/headers";
import { backend } from "@/lib/api";
import { sessionCookie } from "@/lib/api/session";
import type { PasskeyAssertion, PasskeyLoginOptions } from "@/lib/api/types";
import { isApiError } from "@/lib/api/errors";
import { safeNext } from "@/lib/safe-next";

export type SignInState = { sent?: { email: string; devLink?: string }; error?: string };

export async function sendMagicLink(_prev: SignInState, form: FormData): Promise<SignInState> {
  const email = String(form.get("email") ?? "").trim();
  const next = safeNext(String(form.get("next") ?? ""));
  if (!email) return { error: "Enter your email address." };
  try {
    const res = await backend().magicLink({ email, next });
    return { sent: { email, devLink: res.dev_link } };
  } catch (e) {
    return { error: isApiError(e) ? e.message : "Could not send the sign-in link. Try again." };
  }
}

export type PasskeyStart = { options?: PasskeyLoginOptions; error?: string };

/** A fresh challenge for passkey sign-in. */
export async function passkeyStart(): Promise<PasskeyStart> {
  try {
    return { options: await backend().passkeyLoginOptions() };
  } catch (e) {
    return { error: isApiError(e) ? e.message : "Passkey sign-in is not available. Try email instead." };
  }
}

/** Check the signed challenge, set the session cookie and say where to go next. */
export async function passkeyFinish(assertion: PasskeyAssertion, nextPath: string): Promise<{ next?: string; error?: string }> {
  try {
    const res = await backend().passkeyLoginVerify(assertion);
    (await cookies()).set(sessionCookie(res.session_token, res.expires_at));
    return { next: safeNext(nextPath) };
  } catch (e) {
    return { error: isApiError(e) ? e.message : "Could not sign you in with this passkey." };
  }
}
