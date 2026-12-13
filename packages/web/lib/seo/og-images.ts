// Share images as static files (MEM-058). `scripts/build-og.ts` draws one PNG per public page into public/og before
// `next build`, and Workers static assets serve them without running the Worker: no CPU, no request-time drawing.
// Pages name them in their Open Graph and Twitter metadata through ogImageMeta. Blog posts with a cover keep their
// own JPG; a post without one, or a page with no card of its own, shows the card of its section.
import { apiById, catalog, jackpot, rarities } from "../config";
import { errorByCode, errorDocs } from "../errors-docs";
import { legalDocs } from "../legal";
import type { OgCard } from "../og";
import { isReferenceChain, pagedChains } from "../reference-chains";
import { PLATFORM_URL, SITE_URL } from "../site";
import { PAGE_UPDATED, PLATFORM_PATHS } from "./dates";
import { apiCard, chainCard, errorCard, legalCard, ogCard } from "./og-cards";

export const OG_WIDTH = 1200;
export const OG_HEIGHT = 630;
/** Folder under public/ that the build fills; gitignored. */
export const OG_DIR = "og";
/**
 * Part of every image's `?v=` version. The rest is the card's own data, so a new number on a card gets a new URL.
 * Raise it when lib/og.tsx or lib/og-jackpot.tsx draws differently, so caches and social sites fetch the new image.
 */
export const OG_STYLE = 1;

export type OgDraw = { kind: "card"; card: OgCard } | { kind: "jackpot" };

export type OgImage = {
  /** Path of the page the image stands for. */
  page: string;
  /** Path of the PNG on the page's host, under /og. */
  file: string;
  host: "site" | "platform";
  alt: string;
  draw: OgDraw;
};

/** Alt text of the fixed pages, which say what the card shows. */
const FIXED_ALT: Record<string, string> = {
  "/": "Fnchain: open-source functional blockchain APIs you host yourself",
  "/pricing": "Fnchain pricing: three plans and credits per call",
  "/catalog": "Fnchain API catalog: every API, live or planned",
  "/docs": "Fnchain documentation: connect an agent",
  "/docs/mcp": "Connect Fnchain with MCP",
  "/docs/http": "Call Fnchain over HTTP with curl",
  "/docs/mcpfs": "Mount Fnchain as a folder with mcpfs",
  "/docs/cli": "The Fnchain command-line tool",
  "/docs/self-host": "Run Fnchain on your own Cloudflare account",
  "/docs/api": "Fnchain API reference by chain",
  "/docs/errors": "Fnchain error codes",
  "/blog": "Fnchain blog: notes on building blockchain APIs",
  "/jackpot": "Fnchain free jackpot: every spin wins free credits",
};

/** "/" is home.png; every other page keeps its path: /docs/api/evm.tx.decode is /og/docs/api/evm.tx.decode.png. */
export const ogFile = (page: string): string => `/${OG_DIR}/${page === "/" ? "home" : page.slice(1)}.png`;

const image = (page: string, alt: string, draw: OgDraw): OgImage => ({
  page,
  file: ogFile(page),
  host: PLATFORM_PATHS.includes(page) ? "platform" : "site",
  alt,
  draw,
});

/** The image of one page with its own card, or undefined. Builds only that card, so a page pays for one. */
function own(page: string): OgImage | undefined {
  if (page in PAGE_UPDATED) {
    const alt = FIXED_ALT[page] ?? "Fnchain";
    return image(page, alt, page === "/jackpot" ? { kind: "jackpot" } : { kind: "card", card: ogCard(page) });
  }
  const [, section, sub, id, ...rest] = page.split("/");
  if (!id || rest.length) return undefined;
  if (section === "docs" && sub === "api") {
    if (isReferenceChain(id)) {
      if (!pagedChains().includes(id)) return undefined;
      const card = chainCard(id);
      return image(page, `${card.title} in the Fnchain API reference`, { kind: "card", card });
    }
    const api = apiById(id);
    return api ? image(page, `${api.id}: Fnchain API reference`, { kind: "card", card: apiCard(api, api.id) }) : undefined;
  }
  if (section === "docs" && sub === "errors") {
    const e = errorByCode(id);
    return e ? image(page, `Fnchain error code ${e.code}`, { kind: "card", card: errorCard(e) }) : undefined;
  }
  return undefined;
}

function legal(page: string): OgImage | undefined {
  const m = /^\/legal\/([^/]+)$/.exec(page);
  const doc = m?.[1];
  const entry = doc ? legalDocs[doc] : undefined;
  return doc && entry ? image(page, `Fnchain ${entry.title.toLowerCase()}`, { kind: "card", card: legalCard(doc) }) : undefined;
}

/** Every page with its own image: the files the build writes. */
export function ogPages(): string[] {
  return [
    ...Object.keys(PAGE_UPDATED),
    ...pagedChains().map((c) => `/docs/api/${c}`),
    ...catalog.map((a) => `/docs/api/${a.id}`),
    ...errorDocs.map((e) => `/docs/errors/${e.code}`),
    ...Object.keys(legalDocs).map((d) => `/legal/${d}`),
  ];
}

export function ogImages(): OgImage[] {
  return ogPages().map((p) => {
    const img = ogImageOf(p);
    if (!img) throw new Error(`no share image for ${p}`);
    return img;
  });
}

/** The page's own image, if it has one. */
export const ogImageOf = (page: string): OgImage | undefined => own(page) ?? legal(page);

/** The image a page shows: its own, else its section's (a blog post without a cover shows the blog card), else home. */
export function ogImageFor(page: string): OgImage {
  const mine = ogImageOf(page);
  if (mine) return mine;
  const section = page.startsWith("/blog/") ? own("/blog") : undefined;
  const home = own("/");
  if (!home) throw new Error("no home share image");
  return section ?? home;
}

/** FNV-1a, 32 bits, base 36: a short, stable version for the URL. Not a security hash. */
function shortHash(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(36);
}

/** Version of an image: the style number and the data drawn on it. */
export function ogVersion(img: OgImage): string {
  const data = img.draw.kind === "jackpot" ? { prizes: jackpot.prizes, pots: jackpot.pots, rarities } : img.draw.card;
  return shortHash(JSON.stringify([OG_STYLE, img.draw.kind, data]));
}

/** Absolute URL of an image on its own host, with its version. */
export const ogUrl = (img: OgImage): string => `${new URL(img.file, img.host === "platform" ? PLATFORM_URL : SITE_URL).toString()}?v=${ogVersion(img)}`;

/** Open Graph image entry (Twitter reads url and alt from the same object). */
export function ogImageMeta(page: string): { url: string; width: number; height: number; alt: string; type: string } {
  const img = ogImageFor(page);
  return { url: ogUrl(img), width: OG_WIDTH, height: OG_HEIGHT, alt: img.alt, type: "image/png" };
}
