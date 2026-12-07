// What leaves the browser (DEC-073). Every event goes through `sanitizeEvent` (PostHog's `before_send`):
// - URLs keep their path, with ids and token-like segments replaced, and only campaign query params;
// - sensitive routes keep a bare pageview and nothing else;
// - app routes send no autocapture or replay;
// - custom events keep only their declared, coarse properties;
// - an email address in any value is replaced.
import { BUILTIN_EVENTS, allowedProps, isEventName } from "./events";
import { routeClass, textAllowed } from "./routes";

/** Query params kept on a URL. Everything else (token, key, code, next, state, device codes, order ids) goes. */
export const KEPT_PARAMS: ReadonlySet<string> = new Set(["utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content", "ref"]);

/** Dynamic segments that name one record or carry a token: replaced by their route name. */
const DYNAMIC: readonly [RegExp, string][] = [
  [/^\/pay\/[^/]+/, "/pay/[token]"],
  [/^\/mock\/checkout\/[^/]+/, "/mock/checkout/[order]"],
  [/^\/app\/approvals\/[^/]+/, "/app/approvals/[id]"],
  [/^\/app\/logs\/[^/]+/, "/app/logs/[id]"],
];

/** A segment that looks like a secret, an address or a hash: 0x hex, long hex, base58 or base64url of 32+ characters. */
const SECRETISH = /^(?:0x[0-9a-f]{8,}|[0-9a-f]{32,}|[1-9a-hj-np-z]{32,}|[a-z0-9_-]{40,})$/i;
const EMAIL = /[^\s@"'<>]+@[^\s@"'<>]+\.[a-z]{2,}/gi;
const IS_EMAIL = /[^\s@"'<>]+@[^\s@"'<>]+\.[a-z]{2,}/i;

export function sanitizePath(path: string): string {
  let p = path || "/";
  for (const [re, name] of DYNAMIC) p = p.replace(re, name);
  return p
    .split("/")
    .map((s) => {
      let decoded = s;
      try {
        decoded = decodeURIComponent(s);
      } catch {
        decoded = s;
      }
      return SECRETISH.test(decoded) || IS_EMAIL.test(decoded) ? "[redacted]" : s;
    })
    .join("/");
}

/** A URL as analytics may see it. Relative or broken input comes back as a path, or empty. */
export function sanitizeUrl(raw: string): string {
  let u: URL;
  try {
    u = new URL(raw);
  } catch {
    return raw.startsWith("/") ? sanitizePath(raw.split(/[?#]/)[0] ?? "/") : "";
  }
  if (u.protocol !== "http:" && u.protocol !== "https:") return "";
  const sensitive = routeClass(u.pathname) === "sensitive";
  const kept = new URLSearchParams();
  if (!sensitive) for (const [k, v] of u.searchParams) if (KEPT_PARAMS.has(k)) kept.append(k, v.slice(0, 100));
  const q = kept.toString();
  const hash = !sensitive && /^#[a-z0-9-]{1,64}$/i.test(u.hash) ? u.hash : "";
  return `${u.origin}${sanitizePath(u.pathname)}${q ? `?${q}` : ""}${hash}`;
}

type Props = Record<string, unknown>;
const URL_KEY = /(?:url|referrer|href)$/i;
const PATH_KEY = /pathname$/i;

/** Clean every URL-, path- and email-shaped value in one property bag, nested bags and lists included. */
export function sanitizeProps(props: Props | undefined, depth = 0): Props | undefined {
  if (!props) return props;
  const out: Props = {};
  for (const [k, v] of Object.entries(props)) out[k] = cleanValue(k, v, depth);
  return out;
}

function cleanValue(k: string, v: unknown, depth: number): unknown {
  if (typeof v === "string") {
    if (URL_KEY.test(k)) return v === "$direct" ? v : sanitizeUrl(v);
    if (PATH_KEY.test(k)) return sanitizePath(v.split(/[?#]/)[0] ?? "/");
    return v.replace(EMAIL, "[redacted]");
  }
  if (depth >= 3 || v === null || typeof v !== "object") return v;
  if (Array.isArray(v)) return v.map((x) => cleanValue(k, x, depth + 1));
  return sanitizeProps(v as Props, depth + 1);
}

/** Element text and attributes removed from an autocapture chain; links keep a clean path. */
export function stripElementText(chain: string): string {
  return chain
    .replace(/text="(?:[^"\\]|\\.)*"/g, "")
    .replace(/attr__[a-z0-9_-]+="(?:[^"\\]|\\.)*"/gi, "")
    .replace(/href="((?:[^"\\]|\\.)*)"/g, (_, h: string) => `href="${sanitizePath(h.split(/[?#]/)[0] ?? "")}"`);
}

export type Consent = "accepted" | "declined" | "unset";

/** The parts of a PostHog capture result we read and write. */
export interface CaptureLike {
  event: string;
  properties: Props;
  $set?: Props;
  $set_once?: Props;
}

const pathOf = (props: Props): string => {
  const url = props.$current_url;
  if (typeof url === "string") {
    try {
      return new URL(url).pathname;
    } catch {
      return "/";
    }
  }
  return typeof props.$pathname === "string" ? props.$pathname : "/";
};

/** PostHog's own properties (`$…`) and the declared ones. Only a declared one may carry our data. */
function keepDeclared(event: CaptureLike): Props {
  const own: Props = {};
  for (const [k, v] of Object.entries(event.properties)) if (k.startsWith("$") || k === "token" || k === "distinct_id") own[k] = v;
  return isEventName(event.event) ? { ...own, ...allowedProps(event.event, event.properties) } : own;
}

/** `before_send`: the event to send, or null to drop it. */
export function sanitizeEvent<T extends CaptureLike>(event: T | null, consent: Consent): T | null {
  if (!event || consent === "declined") return null;
  const name = event.event;
  if (!isEventName(name) && !BUILTIN_EVENTS.has(name)) return null;
  const path = pathOf(event.properties);
  const cls = routeClass(path);
  if (cls === "sensitive" && name !== "$pageview") return null;
  const interactive = name === "$autocapture" || name === "$rageclick" || name === "$snapshot";
  if (interactive && (consent !== "accepted" || cls !== "public")) return null;
  if ((name === "$identify" || name === "$set") && consent !== "accepted") return null;
  const props = keepDeclared(event);
  if ((name === "$autocapture" || name === "$rageclick") && !textAllowed(path)) {
    delete props.$el_text;
    if (typeof props.$elements_chain === "string") props.$elements_chain = stripElementText(props.$elements_chain);
    if (Array.isArray(props.$elements)) props.$elements = props.$elements.map((el: Props) => ({ tag_name: el.tag_name, nth_child: el.nth_child, nth_of_type: el.nth_of_type }));
  }
  // The proxy hides the visitor's IP, so a location PostHog derived would be the Worker's: skip it.
  const out = { ...event, properties: { ...sanitizeProps(props), $geoip_disable: true } };
  if (event.$set) out.$set = sanitizeProps(event.$set);
  if (event.$set_once) out.$set_once = sanitizeProps(event.$set_once);
  return out;
}
