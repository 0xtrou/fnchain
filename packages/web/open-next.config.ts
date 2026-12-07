import { defineCloudflareConfig } from "@opennextjs/cloudflare";
import staticAssetsIncrementalCache from "@opennextjs/cloudflare/overrides/incremental-cache/static-assets-incremental-cache";

// Prerendered pages are served from the Worker's static assets (MEM-059). Without an incremental cache OpenNext
// falls back to a dummy one, never reads what `next build` prerendered and renders every page on each request,
// far past the 10 ms CPU of Workers Free (MEM-058). This cache is read-only: no KV, R2, D1 or queue binding and
// no writes, so no page may revalidate: marketing pages are plain static and change only on a deploy.
export default defineCloudflareConfig({ incrementalCache: staticAssetsIncrementalCache });
