// The web app's edge guard (ADR-033): the TypeScript twin of
// packages/security/core/src/guard.rs for the Next.js middleware. Policy:
//   active ban (address, or a fingerprint that is not browser-like) -> 403, not reported again
//   severe signature, cross-site or hard ban off                     -> 404 + watch event
//   severe signature, hard ban on, same-site                         -> 403 + watch event
//   anything else                                                    -> pass, untouched, never recorded
// The web has no burst rules: its sensitive calls go to auth.snapfzz.com, where the Worker guard counts them.
// The guard never writes a ban: bans are the owner's manual action from the admin.
import { fingerprint, networkOf, type CfLike } from "./fingerprint";
import { matchSevereSignature, splitUrl } from "./signatures";

export interface GuardSettings {
  hard_ban: boolean;
  auto_watch: boolean;
}
export const DEFAULT_SETTINGS: GuardSettings = { hard_ban: false, auto_watch: true };

/** The snapshot as the security Worker writes it to KV `security:snapshot`. The web uses addresses and fingerprints only. */
export interface BanList {
  ips: string[];
  fps: string[];
  settings: GuardSettings;
}

export interface Lookup {
  hasIp(ip: string): boolean;
  hasFp(fp: string): boolean;
  anyFp: boolean;
  settings: GuardSettings;
}

export const lookupOf = (list: BanList): Lookup => {
  const ips = new Set(list.ips);
  const fps = new Set(list.fps);
  return { hasIp: (ip) => ips.has(ip), hasFp: (fp) => fps.has(fp), anyFp: fps.size > 0, settings: { ...DEFAULT_SETTINGS, ...list.settings } };
};
export const EMPTY_LOOKUP: Lookup = lookupOf({ ips: [], fps: [], settings: DEFAULT_SETTINGS });

/** Parse the KV value; throws on a wrong shape so the snapshot keeps its last good copy. */
export const parseBanList = (text: string | null): BanList => {
  if (text === null) return { ips: [], fps: [], settings: DEFAULT_SETTINGS };
  const data = JSON.parse(text) as Partial<BanList> & { settings?: Partial<GuardSettings> };
  const strings = (v: unknown): v is string[] => Array.isArray(v) && v.every((x) => typeof x === "string");
  const ips = data.ips ?? [];
  const fps = data.fps ?? [];
  if (!strings(ips) || !strings(fps)) throw new Error("ban snapshot shape");
  return { ips, fps, settings: { ...DEFAULT_SETTINGS, ...(data.settings ?? {}) } };
};

/** One watch event, in the shape the security Worker's ingest checks (SecurityEvent in Rust). */
export interface SecurityEvent {
  v: 1;
  id: string;
  at: number;
  surface: "web";
  kind: "severe";
  signature_id: string;
  signature_label: string;
  ip: string;
  fp: string;
  browser_like: boolean;
  components: Record<string, string>;
  network: Record<string, string | number>;
  ban_candidate: boolean;
  cross_site: boolean;
  method: string;
  path: string;
  headers: Record<string, string>;
  status: 403 | 404;
}

export type GuardAction = "pass" | "refuse404" | "refuse403" | "banned403";
export interface Verdict {
  action: GuardAction;
  event?: SecurityEvent;
}

export interface GuardInput {
  request: Request;
  cf: CfLike | undefined;
  bans: Lookup;
  now: number;
  newId: () => string;
}

/** Headers kept in an event: the client's profile only, never cookies, credentials or addresses. */
const KEPT_HEADERS = ["user-agent", "accept", "accept-language", "accept-encoding", "content-type", "content-length", "origin", "host", "sec-ch-ua", "sec-ch-ua-mobile", "sec-ch-ua-platform", "sec-fetch-site", "sec-fetch-mode", "sec-fetch-dest"];
const SECRET_NAME = /private|keystore|xpriv|xprv|secret|seed|mnemonic|passphrase|password|apikey|api_key|authorization|keypair|recovery|signing|token|bearer|session|^(?:code|state|nonce|code_verifier|sig|signature|key|otp|pk|sk|wif)$/i;
const SECRET_VALUE = /^(?:snapfzz|[A-Za-z0-9_\-+/=]{40,}$)/;

export const redactedPath = (rawUrl: string): string => {
  const parts = splitUrl(rawUrl);
  const target = parts?.target ?? "/";
  const [path = "/", query] = target.split(/\?(.*)/s);
  if (!query) return path.slice(0, 512);
  const kept = query.split("&").map((pair) => {
    const [name = "", value = ""] = pair.split(/=(.*)/s);
    let decoded = value;
    try {
      decoded = decodeURIComponent(value.replace(/\+/g, " "));
    } catch {
      decoded = value;
    }
    return SECRET_NAME.test(name) || SECRET_VALUE.test(decoded) ? `${name}=[redacted]` : pair;
  });
  return `${path}?${kept.join("&")}`.slice(0, 512);
};

export const redactedHeaders = (headers: Headers): Record<string, string> => {
  const out: Record<string, string> = {};
  for (const name of KEPT_HEADERS) {
    const v = headers.get(name);
    if (v !== null) out[name] = SECRET_VALUE.test(v) && name !== "user-agent" ? "[redacted]" : v.slice(0, 512);
  }
  return out;
};

export const EVENT_DEDUPE_MS = 60_000;
const MEMORY_LIMIT = 5000;
const reported = new Map<string, number>();
/** Test seam: forget the per-isolate de-duplication memory. */
export const resetGuardState = (): void => reported.clear();

const firstInWindow = (ip: string, id: string, now: number): boolean => {
  const key = `${ip}|${id}`;
  const until = reported.get(key);
  if (until !== undefined && until > now) return false;
  reported.set(key, now + EVENT_DEDUPE_MS);
  if (reported.size > MEMORY_LIMIT) {
    for (const [k, u] of reported) if (u <= now) reported.delete(k);
    if (reported.size > MEMORY_LIMIT) reported.clear();
  }
  return true;
};

export const clientIpOf = (request: Request): string | null => request.headers.get("cf-connecting-ip");
const isCrossSite = (request: Request): boolean => request.headers.get("sec-fetch-site") === "cross-site";

export async function decide(input: GuardInput): Promise<Verdict> {
  const { request, cf, bans, now } = input;
  const ip = clientIpOf(request);
  if (ip && bans.hasIp(ip)) return { action: "banned403" };
  if (bans.anyFp) {
    const fp = await fingerprint(request.headers, cf);
    if (!fp.browserLike && bans.hasFp(fp.fp)) return { action: "banned403" };
  }
  const signature = matchSevereSignature(request.url);
  if (!signature) return { action: "pass" };
  const crossSite = isCrossSite(request);
  const hard = bans.settings.hard_ban && !crossSite;
  const verdict: Verdict = { action: hard ? "refuse403" : "refuse404" };
  if (ip && bans.settings.auto_watch && firstInWindow(ip, signature.id, now)) {
    const fp = await fingerprint(request.headers, cf);
    verdict.event = {
      v: 1,
      id: input.newId(),
      at: now,
      surface: "web",
      kind: "severe",
      signature_id: signature.id,
      signature_label: signature.label,
      ip,
      fp: fp.fp,
      browser_like: fp.browserLike,
      components: fp.components,
      network: networkOf(cf),
      ban_candidate: !fp.browserLike && !crossSite,
      cross_site: crossSite,
      method: request.method.toUpperCase().slice(0, 16),
      path: redactedPath(request.url),
      headers: redactedHeaders(request.headers),
      status: hard ? 403 : 404,
    };
  }
  return verdict;
}

/** Security headers on every refusal, the same as on the signed-in pages (next.config.ts). */
export const REFUSAL_HEADERS: Record<string, string> = {
  "cache-control": "no-store",
  "x-content-type-options": "nosniff",
  "x-frame-options": "DENY",
  "content-security-policy": "frame-ancestors 'none'",
  "referrer-policy": "no-referrer",
  "x-robots-tag": "noindex, nofollow",
};

const page = (title: string, body: string): string =>
  `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="robots" content="noindex"><title>${title}</title></head><body><h1>${title}</h1><p>${body}</p></body></html>`;

export const responseFor = (action: GuardAction): Response | null => {
  const html = { ...REFUSAL_HEADERS, "content-type": "text/html; charset=utf-8" };
  if (action === "refuse404") return new Response(page("Page not found", "The page you asked for does not exist."), { status: 404, headers: html });
  if (action === "refuse403" || action === "banned403") return new Response(page("Access blocked", "This request is not allowed."), { status: 403, headers: html });
  return null;
};
