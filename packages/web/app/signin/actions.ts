"use server";

import { cookies } from "next/headers";
import { backend } from "@/lib/api";
import { LINK_BROWSER_COOKIE, linkBrowserCookie, newLinkBrowser, sessionCookie } from "@/lib/api/session";
import type { PasskeyAssertion, PasskeyLoginOptions } from "@/lib/api/types";
import { isApiError } from "@/lib/api/errors";
import { safeNext } from "@/lib/safe-next";
import { turnstileToken } from "@/lib/turnstile";

export type SignInState = { sent?: { email: string; devLink?: string }; error?: string };

export async function sendMagicLink(_prev: SignInState, form: FormData): Promise<SignInState> {
  const email = String(form.get("email") ?? "").trim();
  const next = safeNext(String(form.get("next") ?? ""));
  if (!email) return { error: "Enter your email address." };
  try {
    // Reuse this browser's binding, so an earlier link from the same browser still works.
    const jar = await cookies();
    const browser = jar.get(LINK_BROWSER_COOKIE)?.value ?? newLinkBrowser();
    const res = await backend().magicLink({ email, next, browser, turnstile: turnstileToken(form) });
    jar.set(linkBrowserCookie(browser));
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
    // The analytics marker (DEC-073): the page removes it and records a sign-in.
    return { next: `${safeNext(nextPath).split("#")[0]}#signed_in` };
  } catch (e) {
    return { error: isApiError(e) ? e.message : "Could not sign you in with this passkey." };
  }
}
