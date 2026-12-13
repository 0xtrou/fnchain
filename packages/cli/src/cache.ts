// A small on-disk cache for the public documents the CLI reads on every `describe` and `call`
// (openapi.json, about 180 KB, and search-index.json). Fresh for 10 minutes; after that one
// conditional request (If-None-Match) checks it, and a 304 costs no body. When the site cannot be
// reached a stale copy is used and the command says so. Only public, unsigned documents go here.
import { createHash } from "node:crypto";
import { readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { privateDir } from "./paths";

export const FRESH_MS = 10 * 60_000;

export type Entry = { url: string; etag: string | null; fetched_at: number; body: string };

export interface DocCache {
  get(url: string): Entry | null;
  put(e: Entry): void;
}

/** Files under `dir`, one per URL. Writes go to a temporary file and are renamed into place. */
export function diskCache(dir: string): DocCache {
  const file = (url: string) => join(dir, `${createHash("sha256").update(url).digest("hex").slice(0, 32)}.json`);
  let usable: boolean | null = null;
  const ok = () => (usable ??= privateDir(dir));
  return {
    get(url) {
      if (!ok()) return null;
      try {
        const e = JSON.parse(readFileSync(file(url), "utf8")) as Entry;
        return e.url === url && typeof e.body === "string" ? e : null;
      } catch {
        return null;
      }
    },
    put(e) {
      if (!ok()) return;
      const path = file(e.url);
      const tmp = `${path}.${process.pid}.tmp`;
      try {
        writeFileSync(tmp, JSON.stringify(e), { mode: 0o600 });
        renameSync(tmp, path);
      } catch {
        // A cache that cannot be written only costs a download next time.
      }
    },
  };
}

/** No cache: tests and FNCHAIN_NO_CACHE=1. */
export const noCache: DocCache = { get: () => null, put: () => {} };
