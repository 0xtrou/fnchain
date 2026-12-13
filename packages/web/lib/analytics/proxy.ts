// The first-party analytics path (ADR-050): `/ingest/*` on each host is forwarded to PostHog by the
// web Worker, so events stay on our own domain and no third-party cookie domain is involved.
// Only the body, the query and a short header allowlist go through: never our cookies (the session
// token is an HTTP-only cookie on the same host) and never an Authorization header.

export const INGEST_PREFIX = "/ingest";
/** PostHog's US cloud, the default when the deploy config sets no host. */
export const DEFAULT_POSTHOG_HOST = "https://us.i.posthog.com";

export const isIngestPath = (path: string): boolean => path === INGEST_PREFIX || path.startsWith(`${INGEST_PREFIX}/`);

/** The ingest host from config, https only; the US cloud when unset or not a URL. */
export function posthogHost(configured: string | undefined): string {
  try {
    const u = new URL(configured ?? DEFAULT_POSTHOG_HOST);
    return u.protocol === "https:" ? u.origin : DEFAULT_POSTHOG_HOST;
  } catch {
    return DEFAULT_POSTHOG_HOST;
  }
}

/** Static files and remote config come from the assets host: us.i.posthog.com → us-assets.i.posthog.com. */
export const assetsHost = (host: string): string => host.replace(/^https:\/\/([a-z]+)\.i\.posthog\.com$/, "https://$1-assets.i.posthog.com");

/** The PostHog app, for links PostHog builds (toolbar, replay): us.i.posthog.com → us.posthog.com. */
export const uiHost = (host: string): string => host.replace(/^https:\/\/([a-z]+)\.i\.posthog\.com$/, "https://$1.posthog.com");

/** Where a `/ingest/...` request goes upstream. */
export function upstreamUrl(url: URL, host: string): string {
  const rest = url.pathname.slice(INGEST_PREFIX.length) || "/";
  const base = /^\/(?:static|array)\//.test(rest) ? assetsHost(host) : host;
  return `${base}${rest}${url.search}`;
}

const FORWARDED = ["content-type", "content-encoding", "accept", "user-agent"] as const;

/**
 * Forward one request. The visitor's IP is not forwarded (no CF-Connecting-IP, no X-Forwarded-For):
 * PostHog sees the Worker's address only, and events ask it to skip GeoIP (`$geoip_disable`).
 */
export async function forwardIngest(req: Request, host: string, doFetch: typeof fetch = fetch): Promise<Response> {
  if (!["GET", "POST", "HEAD", "OPTIONS"].includes(req.method)) return new Response(null, { status: 405 });
  const url = new URL(req.url);
  const headers = new Headers();
  for (const h of FORWARDED) {
    const v = req.headers.get(h);
    if (v) headers.set(h, v);
  }
  const hasBody = req.method === "POST";
  try {
    const res = await doFetch(upstreamUrl(url, host), { method: req.method, headers, body: hasBody ? await req.arrayBuffer() : undefined, redirect: "manual" });
    const out = new Headers();
    // fetch has already decoded the body, so its content-encoding is not passed on.
    for (const h of ["content-type", "cache-control", "etag", "last-modified"]) {
      const v = res.headers.get(h);
      if (v) out.set(h, v);
    }
    return new Response(res.body, { status: res.status, headers: out });
  } catch {
    return new Response(null, { status: 502 });
  }
}
