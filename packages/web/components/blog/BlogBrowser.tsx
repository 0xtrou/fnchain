"use client";
import { useMemo, useState } from "react";
import type { CardPost } from "@/lib/blog/card";
import type { CategoryCount, TagCount } from "@/lib/blog/related";
import { PostCard } from "./PostCard";
import { GITHUB_URL } from "@/lib/site";

const ALL = "All";

/** Category tabs and the Latest grid, with a topic filter in the sidebar. Every card is in the server HTML. */
export function BlogBrowser({ posts, categories, tags }: { posts: CardPost[]; categories: CategoryCount[]; tags: TagCount[] }) {
  const [category, setCategory] = useState<string>(ALL);
  const [tag, setTag] = useState<string | null>(null);
  const shown = useMemo(
    () => posts.filter((p) => (category === ALL || p.category === category) && (!tag || p.tags.some((t) => t.toLowerCase() === tag.toLowerCase()))),
    [posts, category, tag],
  );
  const reset = (): void => { setCategory(ALL); setTag(null); };
  const filtered = category !== ALL || tag !== null;

  return (
    <div className="bhome">
      <div className="bmain">
        <div className="btabs" role="group" aria-label="Filter by category">
          {[{ category: ALL, count: posts.length }, ...categories].map((c) => (
            <button key={c.category} type="button" className="btab" aria-pressed={category === c.category} onClick={() => setCategory(c.category)}>
              {c.category} <span className="btab-n">{c.count}</span>
            </button>
          ))}
        </div>
        <div className="bsec-head">
          <h2 className="bsec-title">{filtered ? "Results" : "Latest"}</h2>
          <p className="faint" role="status">
            {shown.length} {shown.length === 1 ? "post" : "posts"}
            {tag ? <> tagged <b>{tag}</b></> : null}
            {filtered && <> · <button type="button" className="blink" onClick={reset}>Clear filters</button></>}
          </p>
        </div>
        {shown.length > 0 ? (
          <div className="bgrid">{shown.map((p) => <PostCard key={p.slug} p={p} />)}</div>
        ) : (
          <p className="muted bempty">No posts match. <button type="button" className="blink" onClick={reset}>Show all posts</button></p>
        )}
      </div>
      <aside className="bside" aria-label="Blog sidebar">
        <section>
          <h2 className="bside-title">Topics</h2>
          <div className="btags">
            {tags.map((t) => (
              <button key={t.tag} type="button" className="btag" aria-pressed={tag === t.tag} onClick={() => setTag(tag === t.tag ? null : t.tag)}>
                {t.tag} <span className="btab-n">{t.count}</span>
              </button>
            ))}
          </div>
        </section>
        <section>
          <h2 className="bside-title">Follow updates</h2>
          <p className="muted bside-note">Releases and changes, in the repository.</p>
          <a className="blink" href={GITHUB_URL} target="_blank" rel="noopener noreferrer">GitHub <span aria-hidden="true">↗</span></a>
        </section>
      </aside>
    </div>
  );
}
