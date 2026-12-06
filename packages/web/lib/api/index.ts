import { SESSION_COOKIE } from "./session";
// Entry point for server code. Picks the mock or the real Workers, reads the session cookie,
// and turns 401 into a redirect to sign in.
import { cookies } from "next/headers";
import { notFound, redirect } from "next/navigation";
import { isMock, origin } from "../env";
import { isApiError } from "./errors";
import { createHttpBackend } from "./http";
import { getMock, withMockDelay } from "./mock";
import type { Backend } from "./types";

export { SESSION_COOKIE } from "./session";

export function backend(): Backend {
  if (isMock()) return withMockDelay(getMock().backend);
  return createHttpBackend({ auth: origin("SNAPFZZ_AUTH_ORIGIN"), billing: origin("SNAPFZZ_BILLING_ORIGIN"), read: origin("SNAPFZZ_READ_ORIGIN"), api: origin("SNAPFZZ_API_ORIGIN") });
}

export async function sessionToken(): Promise<string | null> {
  return (await cookies()).get(SESSION_COOKIE)?.value ?? null;
}

/** Run a signed-in call. No session, or a 401 from the Worker, sends the person to sign in. A 404 shows the not-found page. */
export async function withSession<T>(fn: (api: Backend, token: string) => Promise<T>, next = "/app"): Promise<T> {
  const token = await sessionToken();
  if (!token) redirect(`/signin?next=${encodeURIComponent(next)}`);
  try {
    return await fn(backend(), token);
  } catch (e) {
    if (isApiError(e) && e.unauthorized) redirect(`/signin?next=${encodeURIComponent(next)}`);
    if (isApiError(e) && e.status === 404) notFound();
    throw e;
  }
}
