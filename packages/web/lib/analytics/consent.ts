// The visitor's analytics choice (DEC-073). One first-party cookie holds it, so the choice made on the
// public site also holds on the console host when both share a parent domain. It stores the choice and nothing else.
import { PLATFORM_URL, SITE_URL } from "../site";
import type { Consent } from "./sanitize";

export const CONSENT_COOKIE = "fnchain_consent";
/** Six months, then we ask again. */
export const CONSENT_MAX_AGE = 180 * 24 * 60 * 60;

export function parseConsent(cookieHeader: string): Consent {
  const m = /(?:^|;\s*)fnchain_consent=(accepted|declined)(?:;|$)/.exec(cookieHeader);
  return (m?.[1] as Consent | undefined) ?? "unset";
}

/** The parent domain two hosts share (at least two labels), or null. */
function sharedParent(a: string, b: string): string | null {
  const x = a.split("."), y = b.split("."), out: string[] = [];
  while (x.length && y.length && x.at(-1) === y.at(-1)) {
    out.unshift(x.pop()!);
    y.pop();
  }
  return out.length >= 2 ? out.join(".") : null;
}

/**
 * The cookie domain on the deployment's own hosts (ADR-054): the parent domain the site and the console
 * share, so both read one choice. None on one shared host (a host-only cookie is enough) and none elsewhere.
 */
export function cookieDomain(hostname: string, site = new URL(SITE_URL).hostname, platform = new URL(PLATFORM_URL).hostname): string | null {
  if (site === platform || (hostname !== site && hostname !== platform)) return null;
  return sharedParent(site, platform);
}

export function consentCookie(value: "accepted" | "declined", hostname: string, secure: boolean, hosts?: { site: string; platform: string }): string {
  const domain = cookieDomain(hostname, hosts?.site, hosts?.platform);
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
