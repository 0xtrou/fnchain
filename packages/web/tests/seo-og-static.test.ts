// Share images are static files (MEM-058): no page may have an image drawn by the Worker at request time.
// - No opengraph-image or twitter-image route file exists under app/.
// - Every public page's Open Graph and Twitter image is an absolute 1200x630 PNG URL under /og on the page's own host
//   (or a blog post's own JPG), and scripts/build-og.ts writes exactly those files.
// - Cloudflare serves /og with a long cache, and the middleware never sees it.
import { describe, expect, test } from "bun:test";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import type { Metadata } from "next";
import { posts } from "../lib/blog";
import { hasCover, socialSrc } from "../lib/blog/covers";
import { PAGE_UPDATED, PLATFORM_PATHS } from "../lib/seo/dates";
import { pageMetadata } from "../lib/seo/metadata";
import { OG_DIR, ogFile, ogImageFor, ogImages, ogPages, ogUrl, ogVersion } from "../lib/seo/og-images";
import { metaFor } from "../lib/seo/pages";
import { PLATFORM_URL, SITE_URL } from "../lib/site";

const web = path.join(import.meta.dir, "..");
const app = path.join(web, "app");
const marketing = path.join(app, "(marketing)");

function filesUnder(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? filesUnder(path.join(dir, e.name)) : [path.join(dir, e.name)]));
}

type Img = { url: string; width?: number; height?: number; alt?: string; type?: string };
const imagesOf = (m: Metadata): { og: Img[]; tw: Img[] } => ({
  og: ((m.openGraph as { images?: Img[] } | undefined)?.images ?? []) as Img[],
  tw: ((m.twitter as { images?: Img[] } | undefined)?.images ?? []) as Img[],
});

/** Metadata of one page, built the way its page.tsx builds it. */
function metadataOf(page: string): Metadata {
  if (page in PAGE_UPDATED) return metaFor(page, page === "/" ? { absoluteTitle: true } : {});
  return pageMetadata({ title: page, description: "x", path: page });
}

describe("no image is drawn at request time", () => {
  test("no opengraph-image or twitter-image route file remains under app/", () => {
    const routes = filesUnder(app).filter((f) => /(opengraph|twitter)-image\.(tsx?|jsx?|png|jpe?g|gif)$/.test(path.basename(f)));
    expect(routes.map((f) => path.relative(web, f))).toEqual([]);
  });

  test("lib/og.tsx reads only from disk, never from the Worker", () => {
    const src = readFileSync(path.join(web, "lib/og.tsx"), "utf8");
    expect(src).not.toContain("getCloudflareContext");
    expect(src).not.toContain("ASSETS");
  });

  test("the web build draws the images before next build", () => {
    const pkg = JSON.parse(readFileSync(path.join(web, "package.json"), "utf8")) as { scripts: Record<string, string> };
    expect(pkg.scripts["og:build"]).toBe("bun scripts/build-og.ts");
    expect(pkg.scripts.build).toMatch(/bun run og:build && next build$/);
  });

  test("Cloudflare serves /og with a year of cache, and the middleware skips it", () => {
    const headers = readFileSync(path.join(web, "public/_headers"), "utf8");
    expect(headers).toMatch(/^\/og\/\*\n {2}Cache-Control: public, max-age=31536000, immutable$/m);
    expect(readFileSync(path.join(web, "middleware.ts"), "utf8")).toContain("|og/|");
    expect(readFileSync(path.join(web, ".gitignore"), "utf8").split("\n")).toContain("public/og/");
  });
});

describe("every public page names a static image", () => {
  const pages = ogPages();

  test("covers every fixed page, chain, API, error code and legal page", () => {
    expect(pages.length).toBeGreaterThan(200);
    expect(new Set(pages).size).toBe(pages.length);
    for (const p of Object.keys(PAGE_UPDATED)) expect(pages).toContain(p);
    for (const p of ["/docs/api/evm", "/docs/api/evm.tx.decode", "/docs/errors/invalid_input", "/legal/terms"]) expect(pages).toContain(p);
  });

  test("every marketing page.tsx builds its metadata with metaFor or pageMetadata", () => {
    for (const f of filesUnder(marketing).filter((x) => path.basename(x) === "page.tsx")) {
      expect({ f: path.relative(web, f), ok: /metaFor\(|pageMetadata\(/.test(readFileSync(f, "utf8")) }).toEqual({ f: path.relative(web, f), ok: true });
    }
  });

  for (const page of pages) {
    test(`${page}: Open Graph and Twitter images are its /og PNG on its own host`, () => {
      const { og, tw } = imagesOf(metadataOf(page));
      const origin = PLATFORM_PATHS.includes(page) ? PLATFORM_URL : SITE_URL;
      const img = ogImageFor(page);
      const url = `${origin}${ogFile(page)}?v=${ogVersion(img)}`;
      expect(og).toEqual([{ url, width: 1200, height: 630, alt: img.alt, type: "image/png" }]);
      expect(tw).toEqual([{ url, alt: img.alt }]);
      expect(img.alt.length).toBeGreaterThan(8);
    });
  }

  test("/jackpot's image is on the platform host, where the page is", () => {
    expect(ogUrl(ogImageFor("/jackpot"))).toStartWith(`${PLATFORM_URL}/og/jackpot.png?v=`);
  });

  test("blog posts show their own JPG, or the blog card when they have none", () => {
    for (const p of posts) {
      const { og, tw } = imagesOf(pageMetadata({ title: p.title, description: p.description, path: `/blog/${p.slug}`, ...(hasCover(p.slug) ? { image: { path: socialSrc(p.slug), width: 1200, height: 630, alt: "cover" } } : {}) }));
      const want = hasCover(p.slug) ? `${SITE_URL}${socialSrc(p.slug)}` : ogUrl(ogImageFor("/blog"));
      expect(og[0]?.url).toBe(want);
      expect(tw[0]?.url).toBe(want);
      if (hasCover(p.slug)) expect(existsSync(path.join(web, "public", socialSrc(p.slug)))).toBe(true);
    }
  });

  test("a page with no card of its own falls back to its section or home", () => {
    expect(ogImageFor("/docs/api/nope").file).toBe("/og/home.png");
    expect(ogImageFor("/blog/a-post").file).toBe("/og/blog.png");
  });

  test("a new number on a card changes its URL", () => {
    const a = ogImageFor("/catalog");
    const b = { ...a, draw: { kind: "card" as const, card: { ...(a.draw.kind === "card" ? a.draw.card : { title: "" }), title: "Changed" } } };
    expect(ogVersion(b)).not.toBe(ogVersion(a));
    expect(ogVersion(a)).toBe(ogVersion(ogImageFor("/catalog")));
  });
});

describe("scripts/build-og.ts writes every named image", () => {
  test("one 1200x630 PNG per image, and nothing else", () => {
    const out = mkdtempSync(path.join(tmpdir(), "og-"));
    const run = Bun.spawnSync(["bun", path.join(web, "scripts/build-og.ts"), out], { cwd: web, stderr: "pipe", stdout: "pipe" });
    expect({ code: run.exitCode, err: run.stderr.toString() }).toEqual({ code: 0, err: "" });
    const want = ogImages().map((i) => i.file.slice(`/${OG_DIR}/`.length)).sort();
    const got = filesUnder(out).map((f) => path.relative(out, f)).sort();
    expect(got).toEqual(want);
    for (const f of got) {
      const buf = readFileSync(path.join(out, f));
      expect(buf.subarray(1, 4).toString("latin1")).toBe("PNG");
      expect([buf.readUInt32BE(16), buf.readUInt32BE(20)]).toEqual([1200, 630]);
    }
    rmSync(out, { recursive: true, force: true });
  }, 120_000);
});
