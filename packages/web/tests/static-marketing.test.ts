// Marketing pages are prerendered and served from the Worker's static assets (MEM-059). A page that reads the
// request (cookies, headers, search params, connection(), force-dynamic, revalidate) turns dynamic again, and on
// Workers Free every render costs more CPU than a request is allowed (MEM-058). These tests fail before that ships:
// - no marketing page or layout, nor anything they import, reaches next/headers or the session helpers;
// - no marketing page reads searchParams or sets a rendering mode;
// - open-next.config.ts keeps the static assets cache and deploy.ts copies the prerendered pages next to it;
// - if a build exists, every marketing route is in its prerender manifest.
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { hasSignedInHint } from "../lib/use-signed-in";
import { SIGNED_IN_HINT_COOKIE } from "../lib/api/session";
import { saleVariants } from "../lib/sale";

const web = path.join(import.meta.dir, "..");
const marketing = path.join(web, "app", "(marketing)");
/** Pages that read the session on purpose: /jackpot is served on the product host and stays dynamic. */
const DYNAMIC_ON_PURPOSE = [path.join(marketing, "jackpot")];

const filesUnder = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? filesUnder(path.join(dir, e.name)) : [path.join(dir, e.name)]));

const isDynamicOnPurpose = (f: string) => DYNAMIC_ON_PURPOSE.some((d) => f.startsWith(d + path.sep));
const entries = filesUnder(marketing).filter((f) => /\.(tsx?|ts)$/.test(f) && !isDynamicOnPurpose(f));
const rootLayout = path.join(web, "app", "layout.tsx");

/** Modules that make a page read the request. */
const FORBIDDEN_IMPORTS = [/from\s+["']next\/headers["']/, /from\s+["']@\/lib\/api["']/, /from\s+["']@\/lib\/api\/index["']/, /from\s+["']@\/lib\/api\/client-ip["']/];
const FORBIDDEN_CALLS = [/\bconnection\s*\(/, /\bunstable_noStore\b/, /\bcookies\s*\(/, /\bheaders\s*\(/, /export\s+const\s+dynamic\s*=\s*["']force-dynamic["']/, /export\s+const\s+revalidate\b/, /\bsearchParams\b/];

function resolveImport(from: string, spec: string): string | null {
  const base = spec.startsWith("@/") ? path.join(web, spec.slice(2)) : spec.startsWith(".") ? path.resolve(path.dirname(from), spec) : null;
  if (!base) return null;
  for (const c of [base, `${base}.ts`, `${base}.tsx`, path.join(base, "index.ts"), path.join(base, "index.tsx")]) {
    if (existsSync(c) && /\.(tsx?)$/.test(c)) return c;
  }
  return null;
}

/** Every web module reachable from `file` through relative and `@/` imports. */
function reachable(file: string, seen = new Set<string>()): Set<string> {
  if (seen.has(file)) return seen;
  seen.add(file);
  const src = readFileSync(file, "utf8");
  for (const m of src.matchAll(/(?:import|export)\s[^;]*?from\s+["']([^"']+)["']|import\(\s*["']([^"']+)["']\s*\)/g)) {
    const target = resolveImport(file, (m[1] ?? m[2])!);
    if (target) reachable(target, seen);
  }
  return seen;
}

describe("marketing pages stay static", () => {
  test("there are marketing pages to check", () => {
    expect(entries.filter((f) => /page\.tsx$/.test(f)).length).toBeGreaterThan(10);
  });

  test("no marketing file, nor anything it imports, reads the request", () => {
    const offenders: string[] = [];
    for (const entry of [rootLayout, ...entries.filter((f) => /(page|layout)\.tsx$/.test(f))]) {
      for (const file of reachable(entry)) {
        const src = readFileSync(file, "utf8");
        for (const re of FORBIDDEN_IMPORTS) if (re.test(src)) offenders.push(`${path.relative(web, entry)} -> ${path.relative(web, file)} imports ${re}`);
      }
    }
    expect(offenders).toEqual([]);
  });

  test("no marketing page or layout calls a request API or sets a rendering mode", () => {
    const offenders: string[] = [];
    for (const f of [rootLayout, ...entries]) {
      const src = readFileSync(f, "utf8").replace(/\/\/.*$/gm, "");
      for (const re of FORBIDDEN_CALLS) if (re.test(src)) offenders.push(`${path.relative(web, f)} matches ${re}`);
    }
    expect(offenders).toEqual([]);
  });

  test("dynamic routes list their pages at build and answer 404 for the rest", () => {
    const dynamicDirs = filesUnder(marketing).filter((f) => /\[[a-z]+\]\/page\.tsx$/.test(f));
    expect(dynamicDirs.length).toBe(4);
    for (const f of dynamicDirs) {
      const src = readFileSync(f, "utf8");
      expect(src).toContain("generateStaticParams");
      expect(src).toContain("export const dynamicParams = false");
    }
  });

  test("/jackpot is the one marketing page that stays dynamic", () => {
    const src = readFileSync(path.join(marketing, "jackpot", "page.tsx"), "utf8");
    expect(src).toContain('export const dynamic = "force-dynamic"');
  });
});

describe("the cache that serves them", () => {
  test("open-next.config.ts uses the static assets incremental cache", () => {
    const src = readFileSync(path.join(web, "open-next.config.ts"), "utf8");
    expect(src).toContain("static-assets-incremental-cache");
    expect(src).toMatch(/incrementalCache:\s*staticAssetsIncrementalCache/);
  });

  test("the deploy script copies the prerendered pages into the assets", () => {
    const deploy = readFileSync(path.join(web, "..", "..", "scripts", "deploy.ts"), "utf8");
    expect(deploy).toContain("scripts/populate-cache.ts");
    expect(deploy.indexOf("opennextjs-cloudflare', 'build'")).toBeLessThan(deploy.indexOf("scripts/populate-cache.ts"));
  });

  test("the wrangler config adds no binding for the cache", () => {
    const wrangler = readFileSync(path.join(web, "wrangler.jsonc"), "utf8");
    for (const binding of ["r2_buckets", "d1_databases", "queues", "durable_objects", "NEXT_INC_CACHE", "NEXT_TAG_CACHE"]) expect(wrangler).not.toContain(binding);
  });
});

describe("a build, when there is one", () => {
  const manifest = path.join(web, ".next", "prerender-manifest.json");
  test.skipIf(!existsSync(manifest))("every marketing route is in the prerender manifest", () => {
    const m = JSON.parse(readFileSync(manifest, "utf8")) as { routes: Record<string, unknown>; dynamicRoutes: Record<string, unknown> };
    const prerendered = new Set(Object.keys(m.routes));
    for (const route of ["/", "/pricing", "/catalog", "/docs", "/docs/api", "/docs/cli", "/docs/errors", "/docs/http", "/docs/mcp", "/docs/mcpfs", "/blog", "/blog/rlp-explained", "/docs/api/evm", "/docs/api/evm.tx.decode", "/docs/errors/invalid_json", "/legal/terms"]) {
      expect(prerendered.has(route)).toBe(true);
    }
    // No prerendered marketing page revalidates: the cache is read-only.
    const revalidating = Object.entries(m.routes).filter(([, v]) => (v as { initialRevalidateSeconds?: number | false }).initialRevalidateSeconds !== false);
    expect(revalidating.map(([r]) => r).filter((r) => !r.startsWith("/og"))).toEqual([]);
    expect(prerendered.has("/jackpot")).toBe(false);
  });
});

describe("what moved to the browser", () => {
  test("the signed-in hint is read from its own cookie only", () => {
    expect(hasSignedInHint("")).toBe(false);
    expect(hasSignedInHint(`${SIGNED_IN_HINT_COOKIE}=1`)).toBe(true);
    expect(hasSignedInHint(`a=b; ${SIGNED_IN_HINT_COOKIE}=1; c=d`)).toBe(true);
    expect(hasSignedInHint(`${SIGNED_IN_HINT_COOKIE}=0`)).toBe(false);
    expect(hasSignedInHint("fnchain_session=1")).toBe(false);
  });

  test("sale variants carry every promotion and the prices without one", () => {
    const v = saleVariants();
    expect(v.windows.map((w) => w.id).sort()).toEqual(Object.keys(v.promos).sort());
    expect(v.none.map((p) => p.id)).toEqual(["lite", "pro", "max"]);
    for (const { sale, prices } of Object.values(v.promos)) {
      expect(sale.yearlyPct).toBeGreaterThan(0);
      expect(prices.every((p) => p.year.percent_off === sale.yearlyPct)).toBe(true);
    }
  });
});
