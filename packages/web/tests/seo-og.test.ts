// Every marketing route has a share card: an opengraph-image next to its page (drawn by lib/og.tsx), or, for blog
// posts, a static 1200x630 JPG named in the post's metadata. The cards say what the pages say, with numbers from the
// catalog and the pricing config.
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { catalog, jackpot, plans } from "../lib/config";
import { errorDocs } from "../lib/errors-docs";
import { catalogStats } from "../lib/catalog-stats";
import { jackpotLadder } from "../lib/og-jackpot";
import { PAGE_UPDATED, PLATFORM_PATHS } from "../lib/seo/dates";
import { apiCard, chainCard, errorCard, legalCard, ogCard } from "../lib/seo/og-cards";

const marketing = path.join(import.meta.dir, "../app/(marketing)");

function pagesUnder(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) return pagesUnder(p);
    return e.name === "page.tsx" ? [dir] : [];
  });
}

describe("every marketing route has a share card", () => {
  const routes = pagesUnder(marketing).map((d) => path.relative(marketing, d) || ".");

  test("finds the routes", () => {
    expect(routes.length).toBeGreaterThanOrEqual(15);
  });

  for (const route of routes) {
    const dir = path.join(marketing, route);
    const isPost = route === "blog/[slug]";
    test(`${route}: opengraph-image${isPost ? " or a static social image" : ""}`, () => {
      if (isPost) {
        // Posts keep their own 1200x630 JPGs (public/blog/covers/<slug>-social.jpg): the page passes them as `image`.
        const src = readFileSync(path.join(dir, "page.tsx"), "utf8");
        expect(src).toContain("socialSrc(");
        expect(src).toContain("SOCIAL_WIDTH");
        return;
      }
      const file = path.join(dir, "opengraph-image.tsx");
      expect(existsSync(file)).toBe(true);
      const src = readFileSync(file, "utf8");
      expect(src).toContain("export const size = { width: 1200, height: 630 }");
      expect(src).toContain('export const contentType = "image/png"');
      expect(src).toMatch(/export const alt = /);
      expect(src).toMatch(/renderOg\(|renderJackpotOg\(/);
    });
  }

  test("the home page also has a twitter image", () => {
    expect(existsSync(path.join(marketing, "twitter-image.tsx"))).toBe(true);
  });
});

describe("cards", () => {
  test("every dated page has one, with an eyebrow, a title and a subtitle (the jackpot has its own)", () => {
    for (const p of Object.keys(PAGE_UPDATED).filter((x) => !PLATFORM_PATHS.includes(x))) {
      const c = ogCard(p);
      expect(c.title.length).toBeGreaterThan(0);
      expect(c.eyebrow?.length ?? 0).toBeGreaterThan(0);
      expect(c.subtitle?.length ?? 0).toBeGreaterThan(0);
      for (const t of [c.title, c.subtitle ?? ""]) expect(t).not.toMatch(/—|!/);
    }
    expect(() => ogCard("/nope")).toThrow();
  });

  test("the home card shows the live API count and the lowest plan price from the config", () => {
    const c = ogCard("/");
    const s = catalogStats();
    expect(c.stats?.[0]).toEqual({ value: String(s.live), label: "live APIs" });
    expect(c.stats?.[2]?.value).toBe(`$${Math.min(...plans.map((p) => p.price_usd_month))}`);
  });

  test("the pricing card shows every plan with its price and credits", () => {
    const c = ogCard("/pricing");
    expect(c.stats).toHaveLength(plans.length);
    plans.forEach((p, i) => expect(c.stats?.[i]?.value).toBe(`$${p.price_usd_month}`));
  });

  test("the catalog card shows live and planned counts", () => {
    const s = catalogStats();
    expect(ogCard("/catalog").stats?.slice(0, 2).map((x) => x.value)).toEqual([String(s.live), String(s.planned)]);
  });

  test("API, chain, error and legal cards", () => {
    const api = catalog[0]!;
    expect(apiCard(api, api.id).title).toBe(api.id);
    expect(apiCard(api, api.id).monoTitle).toBe(true);
    expect(chainCard("evm").title).toBe("EVM APIs");
    expect(chainCard("multi").title).toBe("Multi-chain APIs");
    const e = errorDocs[0]!;
    expect(errorCard(e).title).toBe(e.code);
    expect(errorCard(e).chips).toContain(`HTTP ${e.status}`);
    expect(legalCard("terms").title).toBe("Terms of service");
  });
});

describe("jackpot card", () => {
  test("the ladder is every prize of the config, smallest first, in the colour of its rarity", () => {
    const ladder = jackpotLadder();
    expect(ladder.map((p) => p.credits)).toEqual(jackpot.prizes.map((p) => p.credits).sort((a, b) => a - b));
    expect(new Set(ladder.map((p) => p.color)).size).toBeGreaterThan(1);
    for (const p of ladder) expect(p.color).toMatch(/^#[0-9a-f]{6}$/i);
  });

  test("the card source names both pots from the config and states no rules", () => {
    const src = readFileSync(path.join(import.meta.dir, "../lib/og-jackpot.tsx"), "utf8");
    expect(src).toContain("jackpot.pots.map");
    expect(src).toContain("Every spin wins free credits");
    expect(src).not.toMatch(/per day|cooldown|expire|hours/i);
  });
});
