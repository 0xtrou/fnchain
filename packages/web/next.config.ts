import path from "node:path";
import type { NextConfig } from "next";
import { STATUS_URL } from "./lib/site";
import { signinCsp } from "./lib/turnstile";

const root = path.join(import.meta.dirname, "../..");

const config: NextConfig = {
  // The pricing and catalog JSON live in sibling workspace packages.
  outputFileTracingRoot: root,
  turbopack: { root },
  poweredByHeader: false,
  // PostHog posts to `/ingest/e/` with the slash; middleware.ts redirects every other path itself (ADR-050).
  skipTrailingSlashRedirect: true,
  // The local stack (scripts/dev.ts) serves the site on 127.0.0.1 as well as localhost.
  allowedDevOrigins: ["127.0.0.1", "localhost"],
  // /status goes to the deployment's status page when it has one (NEXT_PUBLIC_FNCHAIN_STATUS_URL, ADR-054).
  async redirects() {
    return STATUS_URL ? [{ source: "/status", destination: STATUS_URL, permanent: false }] : [];
  },
  // Signed-in and sign-in pages never belong in search results, whatever a page's own metadata says.
  async headers() {
    // These pages carry sessions, one-time tokens and consent buttons: never framed (clickjacking),
    // never sending their URL on to another site (sign-in and pay links hold one-time tokens).
    const noindex = [
      { key: "X-Robots-Tag", value: "noindex, nofollow" },
      { key: "X-Frame-Options", value: "DENY" },
      { key: "Content-Security-Policy", value: "frame-ancestors 'none'" },
      { key: "Referrer-Policy", value: "no-referrer" },
    ];
    // Every page (ADR-033): no MIME sniffing, no full URL to other sites, no device APIs, HTTPS only.
    // The rules below come later, so their stricter values win on the signed-in pages.
    const everywhere = [
      { key: "X-Content-Type-Options", value: "nosniff" },
      { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
      { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=()" },
      { key: "Strict-Transport-Security", value: "max-age=31536000" },
    ];
    // The sign-in page also runs Cloudflare Turnstile: its script and iframe, and nothing else foreign.
    const signin = [{ key: "Content-Security-Policy", value: signinCsp(process.env.NODE_ENV !== "production") }];
    const paths = ["/app", "/account", "/signin", "/auth", "/oauth", "/pay", "/mock"].flatMap((p) => [
      { source: p, headers: noindex },
      { source: `${p}/:path*`, headers: noindex },
    ]);
    return [{ source: "/:path*", headers: everywhere }, ...paths, { source: "/signin", headers: signin }];
  },
};

export default config;
