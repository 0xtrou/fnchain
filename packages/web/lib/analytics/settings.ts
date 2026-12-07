// Server side: the analytics settings the root layout hands to the browser. Read by name at run time,
// like the Turnstile key, so a Worker variable works as well as a build variable. No key: null, and
// the browser loads nothing.
import { env } from "../env";
import type { AnalyticsSettings } from "./client";
import { posthogHost, uiHost } from "./proxy";

export function analyticsSettings(): AnalyticsSettings | null {
  const key = env("NEXT_PUBLIC_POSTHOG_KEY");
  if (!key || !/^phc_[A-Za-z0-9]{16,64}$/.test(key)) return null;
  return { key, uiHost: uiHost(posthogHost(env("NEXT_PUBLIC_POSTHOG_HOST"))) };
}
