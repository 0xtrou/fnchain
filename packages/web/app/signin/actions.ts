"use server";

import { backend } from "@/lib/api";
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
