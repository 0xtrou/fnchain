import Link from "next/link";
import type { CardPost } from "@/lib/blog/card";
import { PostCover } from "./PostCover";

export function PostMeta({ p }: { p: Pick<CardPost, "date" | "dateLabel" | "minutes"> }) {
  return (
    <span className="bmeta">
      <time dateTime={p.date}>{p.dateLabel}</time>
      <span aria-hidden="true">·</span>
      <span>{p.minutes} min read</span>
    </span>
  );
}

export function PostCard({ p, headingLevel = 3 }: { p: CardPost; headingLevel?: 2 | 3 }) {
  const H = `h${headingLevel}` as "h2" | "h3";
  return (
    <article className="bcard">
      <PostCover slug={p.slug} title={p.title} category={p.category} />
      <div className="bcard-body">
        <span className="bkicker">{p.category}</span>
        <H className="bcard-title">
          <Link href={`/blog/${p.slug}`} className="bcard-link">{p.title}</Link>
        </H>
        <p className="bcard-sum">{p.summary}</p>
        <PostMeta p={p} />
      </div>
    </article>
  );
}
