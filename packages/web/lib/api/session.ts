export const SESSION_COOKIE = "fnchain_session";

/**
 * A readable mirror of the session cookie, so a prerendered page can switch "Sign in" to "Dashboard" in the
 * browser (MEM-059). It holds no token: "1" means "a session cookie was here", nothing more. The middleware keeps it
 * in step with the real cookie on every request, and logout clears both.
 */
export const SIGNED_IN_HINT_COOKIE = "fnchain_signed_in";

export function signedInHintCookie() {
  return {
    name: SIGNED_IN_HINT_COOKIE,
    value: "1",
    httpOnly: false,
    secure: process.env.NODE_ENV === "production",
    sameSite: "lax" as const,
    path: "/",
    // Long enough for any session; the middleware drops it as soon as the session cookie is gone.
    maxAge: 30 * 24 * 60 * 60,
  };
}

/** Ties a sign-in link to the browser that asked for it (DEC-049). Read only on /auth. */
export const LINK_BROWSER_COOKIE = "fnchain_link_browser";

/** A fresh browser binding: 32 random bytes, base64url. */
export function newLinkBrowser(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  return btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** Lives as long as a link (15 minutes) and is sent only to the link callback. */
export function linkBrowserCookie(value: string) {
  return {
    name: LINK_BROWSER_COOKIE,
    value,
    httpOnly: true,
    secure: process.env.NODE_ENV === "production",
    sameSite: "lax" as const,
    path: "/auth",
    maxAge: 15 * 60,
  };
}

/** Cookie settings for a session token, shared by the email-link callback and passkey sign-in. */
export function sessionCookie(token: string, expiresAt: string) {
  return {
    name: SESSION_COOKIE,
    value: token,
    httpOnly: true,
    secure: process.env.NODE_ENV === "production",
    sameSite: "lax" as const,
    path: "/",
    expires: new Date(expiresAt),
  };
}
