import type { Metadata } from "next";
import { PLATFORM_URL, SITE_URL, TWITTER_SITE } from "../site";
import { ogImageMeta } from "./og-images";

export const SITE_NAME = "Snapfzz";
export const SITE_DESCRIPTION =
  "Snapfzz offers functional blockchain APIs for developers and AI agents: decode, build, quote and verify on-chain data over HTTP, MCP and a CLI. No private keys.";
/** Page titles get " · Snapfzz" from the root template, so the whole title stays within 60 characters. */
export const TITLE_SUFFIX = " · Snapfzz";
export const MAX_TITLE = 60;
export const MAX_DESCRIPTION = 160;
export const MIN_DESCRIPTION = 140;

export const absoluteUrl = (path: string, origin: string = SITE_URL): string => new URL(path, origin).toString();

type PageMeta = {
  /** Page title without the site name. */
  title: string;
  description: string;
  /** Path of the page, starting with "/". It becomes the canonical URL. */
  path: string;
  type?: "website" | "article";
  publishedTime?: string;
  modifiedTime?: string;
  section?: string;
  tags?: string[];
  /** Host the page is served on. Only /jackpot lives on the platform host; every other public page is on the site. */
  host?: "site" | "platform";
  /** Keep the page out of search results (the sitemap leaves it out as well). */
  noindex?: boolean;
  /** Use the title as is, without the site name. */
  absoluteTitle?: boolean;
  /** A static image of the page's own (a blog post's cover), in place of its card under /og (lib/seo/og-images.ts). */
  image?: { path: string; width: number; height: number; alt: string };
};

/**
 * Metadata for a page on the platform host that search engines must not index: the console, the account,
 * sign-in, payment and the mock checkout. The platform host is the base for its URLs, and there is no
 * canonical, so nothing on these pages points back at the marketing site.
 */
export function privateMetadata(title: string, template?: string): Metadata {
  return {
    title: template ? { default: title, template } : title,
    metadataBase: new URL(PLATFORM_URL),
    alternates: { canonical: null },
    robots: { index: false, follow: false },
    openGraph: { url: PLATFORM_URL, siteName: SITE_NAME },
  };
}

/**
 * Title, description, canonical URL, Open Graph and Twitter card for one page. The image is `image` when given,
 * else the page's static card under /og, drawn at build time (lib/seo/og-images.ts): never drawn on request.
 */
export function pageMetadata(m: PageMeta): Metadata {
  const origin = m.host === "platform" ? PLATFORM_URL : SITE_URL;
  const url = absoluteUrl(m.path, origin);
  const fullTitle = m.absoluteTitle ? m.title : `${m.title}${TITLE_SUFFIX}`;
  const img = m.image
    ? { url: absoluteUrl(m.image.path), width: m.image.width, height: m.image.height, alt: m.image.alt }
    : ogImageMeta(m.path);
  return {
    title: m.absoluteTitle ? { absolute: m.title } : m.title,
    description: m.description,
    // Each host resolves its own image and canonical URLs against its own origin.
    ...(m.host === "platform" ? { metadataBase: new URL(origin) } : {}),
    alternates: { canonical: url },
    robots: m.noindex ? { index: false, follow: false } : undefined,
    openGraph: {
      type: m.type ?? "website",
      siteName: SITE_NAME,
      locale: "en_US",
      url,
      title: fullTitle,
      description: m.description,
      images: [img],
      ...(m.type === "article"
        ? { publishedTime: m.publishedTime, modifiedTime: m.modifiedTime ?? m.publishedTime, section: m.section, tags: m.tags, authors: [SITE_NAME] }
        : {}),
    },
    twitter: { card: "summary_large_image", site: TWITTER_SITE, title: fullTitle, description: m.description, images: [{ url: img.url, alt: img.alt }] },
  };
}
