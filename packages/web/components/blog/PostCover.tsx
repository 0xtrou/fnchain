import type { CSSProperties } from "react";
import { BANNER_HEIGHT, BANNER_WIDTH, bannerSrc, coverAlt, coverSrc, COVER_HEIGHT, COVER_WIDTH, hasCover } from "@/lib/blog/covers";
import type { PostCategory } from "@/lib/blog/types";

// A post cover is its WebP thumbnail in public/blog/covers. A post without one falls back to a
// generated brand-token gradient and one line glyph per category.
const GLYPH: Record<PostCategory, string> = {
  Product: "M24 6l4.5 11.5L40 22l-11.5 4.5L24 38l-4.5-11.5L8 22l11.5-4.5zM38 6v8M34 10h8",
  Engineering: "M18 14L8 24l10 10M30 14l10 10-10 10M26 10l-4 28",
  Guides: "M10 10h12a4 4 0 0 1 4 4v24a3 3 0 0 0-3-3H10zM38 10H26M38 10v25H29",
  Changelog: "M10 12h28M10 24h28M10 36h18M36 32v8M32 36h8",
};

/** A stable number from a slug, so each post keeps its own angle. */
export function hashOf(s: string): number {
  let h = 0;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) >>> 0;
  return h;
}

type Props = { slug: string; title: string; category: PostCategory; size?: "card" | "hero"; priority?: boolean };

export function PostCover({ slug, title, category, size = "card", priority = false }: Props) {
  if (hasCover(slug)) {
    return (
      <div className={`cover cover-img cover-${size}`}>
        {/* A plain img keeps the static export free of the image optimizer. Size is fixed by the WebP file. */}
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img
          src={coverSrc(slug)}
          alt={coverAlt(slug, title)}
          width={COVER_WIDTH}
          height={COVER_HEIGHT}
          loading={priority ? "eager" : "lazy"}
          fetchPriority={priority ? "high" : "auto"}
          decoding="async"
        />
      </div>
    );
  }
  const h = hashOf(slug);
  const style = { "--cv-angle": `${(h % 8) * 45 + 20}deg`, "--cv-x": `${20 + (h % 5) * 15}%` } as CSSProperties;
  return (
    <div className={`cover cover-${category.toLowerCase()} cover-${size}`} style={style} role="img" aria-label={coverAlt(slug, title)}>
      <svg viewBox="0 0 48 48" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d={GLYPH[category]} />
      </svg>
      <span className="cover-tag">{category}</span>
    </div>
  );
}

/**
 * The hero at the top of a post page: the wide banner, or on phones the thumbnail, which keeps its words readable.
 * A post without images gets the generated cover.
 */
export function PostBanner({ slug, title, category }: { slug: string; title: string; category: PostCategory }) {
  if (!hasCover(slug)) return <PostCover slug={slug} title={title} category={category} size="hero" priority />;
  return (
    <div className="cover cover-img cover-banner">
      <picture>
        <source media="(max-width: 640px)" srcSet={coverSrc(slug)} width={COVER_WIDTH} height={COVER_HEIGHT} />
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={bannerSrc(slug)} alt={coverAlt(slug, title)} width={BANNER_WIDTH} height={BANNER_HEIGHT} loading="eager" fetchPriority="high" decoding="async" />
      </picture>
    </div>
  );
}
