import type { CSSProperties } from "react";
import type { PostCategory } from "@/lib/blog/types";

// Generated cover: a brand-token gradient and one line glyph per category. No image files.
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

export function PostCover({ slug, category, size = "card" }: { slug: string; category: PostCategory; size?: "card" | "hero" }) {
  const h = hashOf(slug);
  const style = { "--cv-angle": `${(h % 8) * 45 + 20}deg`, "--cv-x": `${20 + (h % 5) * 15}%` } as CSSProperties;
  return (
    <div className={`cover cover-${category.toLowerCase()} cover-${size}`} style={style} aria-hidden="true">
      <svg viewBox="0 0 48 48" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
        <path d={GLYPH[category]} />
      </svg>
      <span className="cover-tag">{category}</span>
    </div>
  );
}
