export const SESSION_COOKIE = "snapfzz_session";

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
