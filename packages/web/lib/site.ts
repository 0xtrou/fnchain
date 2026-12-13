// Deployment settings the site is built with (ADR-054). Fnchain is self-hosted and has no public host of its
// own: every host is configuration, set as NEXT_PUBLIC_* vars in the deploy config and inlined at build time
// (scripts/deploy.ts refuses to deploy without them). Unset, they are the local stack of scripts/dev.ts.
// The public site and the signed-in product may share one host (DEC-037).
/** Where the source lives. One constant, so moving the repository is a one-line change. */
export const GITHUB_URL = "https://github.com/Snapfzz/fnchain";
/** The self-host guide in the repository. */
export const SELF_HOST_URL = `${GITHUB_URL}/blob/main/docs/self-host.md`;
export const MCP_URL = process.env.NEXT_PUBLIC_FNCHAIN_MCP_URL || "http://127.0.0.1:8792/mcp";
export const API_URL = process.env.NEXT_PUBLIC_FNCHAIN_API_URL || "http://127.0.0.1:8787";
/** Public uptime page, if the operator runs one. Empty: no Status link anywhere. */
export const STATUS_URL = process.env.NEXT_PUBLIC_FNCHAIN_STATUS_URL || "";
/** Canonical origin of every public page, whatever host a build or a preview runs on. */
export const SITE_URL = process.env.NEXT_PUBLIC_FNCHAIN_SITE_URL || "http://localhost:3000";
/** Canonical origin of the signed-in product and of the one public page that lives there: /jackpot (DEC-037). */
export const PLATFORM_URL = process.env.NEXT_PUBLIC_FNCHAIN_PLATFORM_URL || "http://localhost:3000";
/**
 * Billing, plans, checkout, benefits, draws and the jackpot (ADR-054). Off unless the deploy config sets
 * `billing.enabled`, which scripts/deploy.ts passes as NEXT_PUBLIC_FNCHAIN_BILLING=1. With it off the site
 * hides pricing, checkout and the jackpot, and those pages answer 404.
 */
export const BILLING_ENABLED = process.env.NEXT_PUBLIC_FNCHAIN_BILLING === "1";
