// The browser side of product analytics (DEC-073, ADR-050). PostHog loads only when a project key is
// set and the visitor has not declined; without a key every function here does nothing and no script loads.
// - Before a choice: memory only (no cookie, no localStorage), anonymous pageviews and product events.
// - Accepted: first-party cookie and localStorage, masked autocapture and replay on public pages, identify.
// - Declined (or Do Not Track / Global Privacy Control): nothing is sent, and anything stored is removed.
import type { PostHog } from "posthog-js";
import { allowedProps, docsSearchProps, type EventName, type EventProps } from "./events";
import { REPLAY_BLOCK_SELECTOR, replayAllowed } from "./routes";
import { sanitizeEvent, type CaptureLike, type Consent } from "./sanitize";

/** Same-origin path the Worker forwards to PostHog (middleware, lib/analytics/proxy.ts). */
export const API_HOST = "/ingest";

export type AnalyticsSettings = { key: string; uiHost: string };

let settings: AnalyticsSettings | null = null;
let consent: Consent = "unset";
let ph: PostHog | null = null;
let loading: Promise<PostHog | null> | null = null;
let identity: { id: string; props: Record<string, string> } | null = null;
let lastPlan: string | null | undefined;
let currentPath = "/";
let lastPageview: string | null = null;

/** Called once by the provider with the server's settings (null when there is no key). */
export function configureAnalytics(s: AnalyticsSettings | null, initial: Consent): void {
  settings = s;
  consent = initial;
}

export const analyticsEnabled = (): boolean => settings !== null;
export const currentConsent = (): Consent => consent;
/** Whether PostHog has been asked to load in this page. */
export const analyticsLoading = (): boolean => loading !== null;

function load(): Promise<PostHog | null> {
  if (!settings || consent === "declined" || typeof window === "undefined") return Promise.resolve(null);
  const s = settings;
  loading ??= import("posthog-js").then(({ default: posthog }) => {
    const accepted = consent === "accepted";
    posthog.init(s.key, {
      api_host: API_HOST,
      ui_host: s.uiHost,
      person_profiles: "identified_only",
      persistence: accepted ? "localStorage+cookie" : "memory",
      disable_persistence: !accepted,
      // Pageviews are sent by the provider on every route change, so the client router is covered.
      capture_pageview: false,
      capture_pageleave: false,
      // Clicks are captured, then before_send keeps them only after consent and only on public pages.
      autocapture: true,
      mask_all_element_attributes: true,
      mask_all_text: false,
      rageclick: true,
      capture_heatmaps: false,
      capture_dead_clicks: false,
      capture_performance: false,
      capture_exceptions: false,
      disable_session_recording: true,
      session_recording: { maskAllInputs: true, blockSelector: REPLAY_BLOCK_SELECTOR, maskTextSelector: "[data-ph-mask]" },
      advanced_disable_flags: true,
      disable_surveys: true,
      disable_product_tours: true,
      disable_conversations: true,
      disable_web_experiments: true,
      disable_external_dependency_loading: !accepted,
      respect_dnt: true,
      before_send: (e) => sanitizeEvent(e as unknown as CaptureLike | null, consent) as unknown as typeof e,
    });
    ph = posthog;
    applyConsent();
    return posthog;
  });
  return loading;
}

/** Remove what PostHog may have stored in this browser. */
function clearStored(): void {
  for (const store of [window.localStorage, window.sessionStorage]) {
    try {
      for (const k of Object.keys(store)) if (k.startsWith("ph_") || k.startsWith("__ph")) store.removeItem(k);
    } catch {
      // storage blocked: nothing stored either
    }
  }
  for (const c of document.cookie.split(/;\s*/)) {
    const name = c.split("=")[0] ?? "";
    if (!name.startsWith("ph_")) continue;
    const host = window.location.hostname;
    for (const d of ["", `; domain=${host}`, `; domain=.${host.split(".").slice(-2).join(".")}`]) document.cookie = `${name}=; Max-Age=0; path=/${d}`;
  }
}

function applyConsent(): void {
  if (!ph) return;
  if (consent === "accepted") {
    ph.set_config({ persistence: "localStorage+cookie", disable_persistence: false, disable_external_dependency_loading: false });
    if (identity) ph.identify(identity.id, identity.props);
    applyReplay();
  } else {
    ph.stopSessionRecording();
    ph.set_config({ persistence: "memory", disable_persistence: true, disable_external_dependency_loading: true });
    if (consent === "declined") {
      ph.reset();
      clearStored();
    }
  }
}

function applyReplay(): void {
  if (!ph) return;
  if (consent === "accepted" && replayAllowed(currentPath)) ph.startSessionRecording();
  else ph.stopSessionRecording();
}

/** The visitor chose. Starts PostHog after an accept, stops and clears it after a decline. */
export function setConsent(next: Consent): void {
  consent = next;
  if (ph) applyConsent();
  else if (next !== "declined") void load();
}

/** A route change in the app: one pageview, and replay on or off for the new route. */
export function pageview(pathname: string): void {
  // The same route again (a re-render, React's double effects in dev) is not a new pageview.
  if (pathname === lastPageview) return;
  lastPageview = pathname;
  currentPath = pathname;
  void load().then((p) => {
    if (!p) return;
    applyReplay();
    p.capture("$pageview");
  });
}

/** A product event from the list in events.ts. Unknown properties never leave the browser. */
export function track<E extends EventName>(name: E, ...props: EventProps[E] extends Record<string, never> ? [] : [EventProps[E]]): void {
  const clean = allowedProps(name, (props[0] ?? {}) as Record<string, unknown>);
  void load().then((p) => p?.capture(name, clean));
}

const ACCOUNT_ID = /^acc_[A-Za-z0-9]{1,64}$/;

/**
 * The signed-in account: the internal id only, never the email, with coarse person properties.
 * Identify runs only after an accept. A plan id different from the last one seen sends plan_changed.
 */
export function identify(accountId: string, props: { plan_id?: string | null; created_month?: string }): void {
  if (!ACCOUNT_ID.test(accountId)) return;
  const person: Record<string, string> = {};
  if (props.plan_id !== undefined) person.plan_id = props.plan_id ?? "none";
  if (props.created_month && /^\d{4}-\d{2}$/.test(props.created_month)) person.created_month = props.created_month;
  identity = { id: accountId, props: person };
  if (props.plan_id !== undefined) {
    const plan = props.plan_id ?? "none";
    if (lastPlan !== undefined && lastPlan !== null && lastPlan !== plan) track("plan_changed", { plan_id: plan, from_plan_id: lastPlan });
    lastPlan = plan;
  }
  void load().then((p) => {
    if (p && consent === "accepted") p.identify(accountId, person);
  });
}

/** Sign-out: forget the account in this browser. */
export function resetIdentity(): void {
  identity = null;
  lastPlan = undefined;
  ph?.reset();
}

let searchTimer: ReturnType<typeof setTimeout> | undefined;
/** A docs search, sent once the visitor stops typing for a second: length and count, never the text. */
export function trackDocsSearch(query: string, resultCount: number): void {
  if (searchTimer) clearTimeout(searchTimer);
  if (!query.trim()) return;
  searchTimer = setTimeout(() => track("docs_search", docsSearchProps(query, resultCount)), 1000);
}
