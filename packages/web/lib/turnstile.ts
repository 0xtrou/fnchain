// Cloudflare Turnstile on the sign-in forms. The widget runs in the browser; the auth Worker
// checks the token with Cloudflare (siteverify) before it sends a link or starts a social sign-in.
import { env } from "./env";

/** The form field Turnstile fills, and the one the server actions read. */
export const TURNSTILE_FIELD = "cf-turnstile-response";
/** Rendered into the token and checked by the auth Worker (TURNSTILE_ACTION there). */
export const TURNSTILE_ACTION = "signin";
export const TURNSTILE_SCRIPT = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
/** Hosts the page must allow (CSP) for the widget: its script and its iframe. */
export const TURNSTILE_ORIGIN = "https://challenges.cloudflare.com";

/**
 * The public site key. Read by name at run time, so a Worker variable works as well as a build
 * variable (a literal `process.env.NEXT_PUBLIC_…` would be frozen at build). Empty: no widget.
 */
export function turnstileSiteKey(): string | undefined {
  return env("NEXT_PUBLIC_TURNSTILE_SITE_KEY");
}

/** The token the form carried, trimmed; undefined when absent or not text. */
export function turnstileToken(form: FormData): string | undefined {
  const v = form.get(TURNSTILE_FIELD);
  return typeof v === "string" && v.trim() ? v.trim() : undefined;
}

/** Narrow cards (a 360px phone leaves 288px) use the compact widget; the rest fill the row. */
export function turnstileSize(width: number): "flexible" | "compact" {
  return width < 300 ? "compact" : "flexible";
}

/** The site's theme, not the system's: the toggle sets `data-theme` on the page. */
export function turnstileTheme(dataTheme: string | undefined, systemDark: boolean): "light" | "dark" {
  if (dataTheme === "dark" || dataTheme === "light") return dataTheme;
  return systemDark ? "dark" : "light";
}

/** The page's Content-Security-Policy for the sign-in pages: Turnstile's script and frame only. */
export function signinCsp(dev: boolean): string {
  return [
    "frame-ancestors 'none'",
    `script-src 'self' 'unsafe-inline'${dev ? " 'unsafe-eval'" : ""} ${TURNSTILE_ORIGIN}`,
    `frame-src ${TURNSTILE_ORIGIN}`,
  ].join("; ");
}
