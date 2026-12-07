"use client";

// Product analytics for every route (DEC-073, ADR-050), mounted once in the root layout.
// Without a project key it renders nothing and loads nothing.
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useSyncExternalStore } from "react";
import { configureAnalytics, pageview, resetIdentity, setConsent, track, type AnalyticsSettings } from "@/lib/analytics/client";
import { consentCookie, effectiveConsent, parseConsent, privacySignal } from "@/lib/analytics/consent";

/** The page that opens the cookie choice again (the footer link) sends this event. */
export const OPEN_COOKIE_SETTINGS = "snapfzz:cookie-settings";

/** One-off markers the server adds after sign-in and sign-out. They carry no data and are removed at once. */
const AUTH_MARKERS = { "#signed_in": "sign_in", "#signed_up": "sign_up", "#signed_out": "sign_out" } as const;

let configured = false;
function configureOnce(settings: AnalyticsSettings) {
  if (configured || typeof window === "undefined") return;
  configured = true;
  configureAnalytics(settings, effectiveConsent(parseConsent(document.cookie), privacySignal(navigator as Navigator & { globalPrivacyControl?: boolean })));
}

function consumeAuthMarker() {
  const marker = window.location.hash as keyof typeof AUTH_MARKERS;
  const kind = AUTH_MARKERS[marker];
  if (!kind) return;
  window.history.replaceState(window.history.state, "", window.location.pathname + window.location.search);
  if (kind === "sign_out") resetIdentity();
  else track(kind);
}

// Whether the cookie choice is showing: open on a first visit without a privacy signal, and again from
// the footer link. A small store, so the server render (closed) and the first browser render agree.
let noteOpen: boolean | null = null;
const listeners = new Set<() => void>();
const setNoteOpen = (v: boolean) => {
  noteOpen = v;
  for (const l of listeners) l();
};
const noteSnapshot = (): boolean => {
  noteOpen ??= parseConsent(document.cookie) === "unset" && !privacySignal(navigator as Navigator & { globalPrivacyControl?: boolean });
  return noteOpen;
};
const noteSubscribe = (l: () => void) => {
  listeners.add(l);
  const reopen = () => setNoteOpen(true);
  window.addEventListener(OPEN_COOKIE_SETTINGS, reopen);
  return () => {
    listeners.delete(l);
    window.removeEventListener(OPEN_COOKIE_SETTINGS, reopen);
  };
};

export function AnalyticsProvider({ settings }: { settings: AnalyticsSettings | null }) {
  // Configure during render, so child components' effects (identify, events) already see the settings.
  if (settings) configureOnce(settings);
  const pathname = usePathname();
  const open = useSyncExternalStore(noteSubscribe, noteSnapshot, () => false);

  useEffect(() => {
    if (!settings) return;
    consumeAuthMarker();
    pageview(pathname);
  }, [settings, pathname]);

  if (!settings || !open) return null;
  const choose = (value: "accepted" | "declined") => {
    document.cookie = consentCookie(value, window.location.hostname, window.location.protocol === "https:");
    setConsent(value);
    setNoteOpen(false);
  };
  return (
    <section className="cookie-note" role="region" aria-label="Cookie choice">
      <p>
        We use cookies and similar tools to understand how the site is used. Until you accept, we only count anonymous page visits and store nothing in your browser.{" "}
        <Link href="/legal/privacy#cookies">Privacy policy</Link>
      </p>
      <div className="cookie-note-actions">
        <button type="button" className="btn sm" onClick={() => choose("declined")}>Decline</button>
        <button type="button" className="btn sm" onClick={() => choose("accepted")}>Accept</button>
      </div>
    </section>
  );
}

/** The footer's "Cookie settings" link. Shown only when analytics is on. */
export function CookieSettingsLink({ enabled }: { enabled: boolean }) {
  if (!enabled) return null;
  return (
    <button type="button" className="footer-linkbtn" onClick={() => window.dispatchEvent(new Event(OPEN_COOKIE_SETTINGS))}>
      Cookie settings
    </button>
  );
}
