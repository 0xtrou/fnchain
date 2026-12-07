import type { Metadata } from "next";
import { SITE_URL } from "../site";

export const SITE_NAME = "Snapfzz";
export const SITE_DESCRIPTION =
  "Blockchain APIs for developers and AI agents. Decode, build, quote and verify on-chain data. Unsigned transactions only, no private keys.";
/** Page titles get " · Snapfzz" from the root template, so the whole title stays within 60 characters. */
export const TITLE_SUFFIX = " · Snapfzz";
export const MAX_TITLE = 60;
export const MAX_DESCRIPTION = 155;

export const absoluteUrl = (path: string): string => new URL(path, SITE_URL).toString();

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
  /** Keep the page out of search results (the sitemap leaves it out as well). */
  noindex?: boolean;
  /** Use the title as is, without the site name. */
  absoluteTitle?: boolean;
  /** A static image for the Open Graph and Twitter cards, in place of an opengraph-image file. */
  image?: { path: string; width: number; height: number; alt: string };
};

/**
 * Title, description, canonical URL, Open Graph and Twitter card for one page. The images come from the
 * opengraph-image and twitter-image files next to the page, or from the nearest parent segment, or from `image`.
 */
export function pageMetadata(m: PageMeta): Metadata {
  const url = absoluteUrl(m.path);
  const fullTitle = m.absoluteTitle ? m.title : `${m.title}${TITLE_SUFFIX}`;
  return {
    title: m.absoluteTitle ? { absolute: m.title } : m.title,
    description: m.description,
    alternates: { canonical: url },
    robots: m.noindex ? { index: false, follow: false } : undefined,
    openGraph: {
      type: m.type ?? "website",
      siteName: SITE_NAME,
      locale: "en_US",
      url,
      title: fullTitle,
      description: m.description,
      ...(m.image ? { images: [{ url: absoluteUrl(m.image.path), width: m.image.width, height: m.image.height, alt: m.image.alt }] } : {}),
      ...(m.type === "article"
        ? { publishedTime: m.publishedTime, modifiedTime: m.modifiedTime ?? m.publishedTime, section: m.section, tags: m.tags, authors: [SITE_NAME] }
        : {}),
    },
    twitter: { card: "summary_large_image", site: "@_solo_engineer", title: fullTitle, description: m.description, ...(m.image ? { images: [{ url: absoluteUrl(m.image.path), alt: m.image.alt }] } : {}) },
  };
}
