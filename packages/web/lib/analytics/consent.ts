// The visitor's analytics choice (DEC-073). One first-party cookie holds it, so the choice made on
// snapfzz.com also holds on platform.snapfzz.com. It stores the choice and nothing else.
import type { Consent } from "./sanitize";

export const CONSENT_COOKIE = "snapfzz_consent";
/** Six months, then we ask again. */
export const CONSENT_MAX_AGE = 180 * 24 * 60 * 60;

export function parseConsent(cookieHeader: string): Consent {
  const m = /(?:^|;\s*)snapfzz_consent=(accepted|declined)(?:;|$)/.exec(cookieHeader);
  return (m?.[1] as Consent | undefined) ?? "unset";
}

/** The registrable domain for the cookie on our hosts, so both hosts share it; none elsewhere (localhost, previews). */
export function cookieDomain(hostname: string): string | null {
  return hostname === "snapfzz.com" || hostname.endsWith(".snapfzz.com") ? "snapfzz.com" : null;
}

export function consentCookie(value: "accepted" | "declined", hostname: string, secure: boolean): string {
  const domain = cookieDomain(hostname);
  return [`${CONSENT_COOKIE}=${value}`, "Path=/", `Max-Age=${CONSENT_MAX_AGE}`, "SameSite=Lax", domain ? `Domain=${domain}` : "", secure ? "Secure" : ""].filter(Boolean).join("; ");
}

/** Do Not Track or Global Privacy Control: we treat either as a decline until the visitor accepts. */
export function privacySignal(nav: { doNotTrack?: string | null; globalPrivacyControl?: boolean } | undefined): boolean {
  if (!nav) return false;
  return nav.globalPrivacyControl === true || nav.doNotTrack === "1" || nav.doNotTrack === "yes";
}

/** The choice in force: the stored one, else a decline when the browser asks not to be tracked, else none yet. */
export function effectiveConsent(stored: Consent, signal: boolean): Consent {
  if (stored !== "unset") return stored;
  return signal ? "declined" : "unset";
}
