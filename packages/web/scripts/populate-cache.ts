// Puts what `next build` prerendered where the Worker reads it (MEM-059).
//
// `opennextjs-cloudflare build` leaves the prerendered pages in `.open-next/cache`. The static assets incremental
// cache (open-next.config.ts) reads them from the Worker's assets under `cdn-cgi/_next_cache`, so they must be copied
// there before `wrangler deploy` or `wrangler dev`. `opennextjs-cloudflare deploy` and `preview` do this themselves;
// scripts/deploy.ts runs `wrangler deploy` directly, so it calls this script.
import { cpSync, existsSync, readdirSync, rmSync } from "node:fs";
import path from "node:path";
import { CACHE_DIR } from "@opennextjs/cloudflare/overrides/incremental-cache/static-assets-incremental-cache";

const root = path.join(import.meta.dirname, "..", ".open-next");
const from = path.join(root, "cache");
const to = path.join(root, "assets", CACHE_DIR);

if (!existsSync(from) || readdirSync(from).length === 0) {
  console.error("populate-cache: .open-next/cache is empty; run `opennextjs-cloudflare build` first");
  process.exit(1);
}
// A clean copy: a page removed since the last build must not linger as an asset.
rmSync(to, { recursive: true, force: true });
cpSync(from, to, { recursive: true });
console.log(`populate-cache: ${path.relative(process.cwd(), from)} -> ${path.relative(process.cwd(), to)}`);
