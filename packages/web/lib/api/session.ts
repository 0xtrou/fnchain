export const SESSION_COOKIE = "snapfzz_session";

/** Ties a sign-in link to the browser that asked for it (DEC-049). Read only on /auth. */
export const LINK_BROWSER_COOKIE = "snapfzz_link_browser";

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
