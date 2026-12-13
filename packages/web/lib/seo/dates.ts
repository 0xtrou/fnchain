// Real dates for pages that have no date of their own. Blog posts and API versions carry theirs.
/** First public release of the platform and its docs (catalog `released_at` of the first API). */
export const LAUNCH_DATE = "2026-12-05";
/** Last change to each fixed public page, as an ISO day. Update the entry when the page changes in substance. */
export const PAGE_UPDATED: Record<string, string> = {
  "/": "2026-12-13",
  "/pricing": "2026-12-07",
  "/catalog": "2026-12-07",
  "/docs": "2026-12-07",
  "/docs/mcp": "2026-12-07",
  "/docs/mcpfs": "2026-12-07",
  "/docs/http": "2026-12-07",
  "/docs/cli": "2026-12-07",
  "/docs/self-host": "2026-12-13",
  "/docs/api": "2026-12-07",
  "/docs/errors": "2026-12-07",
  "/blog": "2026-12-05",
  "/jackpot": "2026-12-07",
};
/** Public pages served on the platform host (DEC-037); every other path in PAGE_UPDATED is on the site. */
export const PLATFORM_PATHS: readonly string[] = ["/jackpot"];
