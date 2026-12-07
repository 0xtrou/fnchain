import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { Inline } from "@/components/Inline";
import { JsonLd } from "@/components/JsonLd";
import { PostCard } from "@/components/blog/PostCard";
import { PostBanner } from "@/components/blog/PostCover";
import { Rail } from "@/components/blog/Rail";
import { blocksOf, postBySlug, postDate, posts, readingMinutes, wordCount } from "@/lib/blog";
import { cardOf } from "@/lib/blog/card";
import { socialSrc, SOCIAL_HEIGHT, SOCIAL_WIDTH, coverAlt, hasCover } from "@/lib/blog/covers";
import { adjacentPosts, moreInCategory, rankRelated } from "@/lib/blog/related";
import type { Block } from "@/lib/blog";
import { absoluteUrl, pageMetadata } from "@/lib/seo/metadata";
import { blogPosting, breadcrumbs } from "@/lib/seo/jsonld";

const RELATED_COUNT = 6;
const MORE_COUNT = 8;

type Params = { slug: string };
export const dynamicParams = false;
export function generateStaticParams(): Params[] {
  return posts.map((p) => ({ slug: p.slug }));
}

export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { slug } = await params;
  const p = postBySlug(slug);
  if (!p) return {};
  return pageMetadata({
    title: p.title,
    description: p.description,
    path: `/blog/${p.slug}`,
    type: "article",
    publishedTime: p.date,
    modifiedTime: p.updated ?? p.date,
    section: p.category,
    tags: p.tags,
    image: hasCover(p.slug) ? { path: socialSrc(p.slug), width: SOCIAL_WIDTH, height: SOCIAL_HEIGHT, alt: coverAlt(p.slug, p.title) } : undefined,
  });
}

function BlockView({ b }: { b: Block }) {
  switch (b.t) {
    case "h2":
      return <h2 id={b.id}><a href={`#${b.id}`} className="anchor">{b.text}</a></h2>;
    case "h3":
      return <h3 id={b.id}>{b.text}</h3>;
    case "p":
      return <p><Inline text={b.text} /></p>;
    case "ul":
      return <ul>{b.items.map((i) => <li key={i}><Inline text={i} /></li>)}</ul>;
    case "ol":
      return <ol>{b.items.map((i) => <li key={i}><Inline text={i} /></li>)}</ol>;
    case "note":
      return <aside className="note"><Inline text={b.text} /></aside>;
    case "table":
      return (
        <div className="table-wrap">
          <table>
            <thead><tr>{b.head.map((h) => <th key={h}>{h}</th>)}</tr></thead>
            <tbody>{b.rows.map((r) => <tr key={r.join("|")}>{r.map((c, i) => <td key={i}><Inline text={c} /></td>)}</tr>)}</tbody>
          </table>
        </div>
      );
    case "code":
      return (
        <figure className="codefig">
          {b.title && <figcaption>{b.title}</figcaption>}
          <pre className="code"><code>{b.text}</code></pre>
        </figure>
      );
  }
}

export default async function PostPage({ params }: { params: Promise<Params> }) {
  const { slug } = await params;
  const post = postBySlug(slug);
  if (!post) notFound();
  const blocks = blocksOf(post);
  const toc = blocks.filter((b): b is Extract<Block, { t: "h2" }> => b.t === "h2");
  const path = `/blog/${post.slug}`;
  const related = rankRelated(post, posts, RELATED_COUNT);
  const { previous, next } = adjacentPosts(post, posts);
  const more = moreInCategory(post, posts, [...related, previous, next].flatMap((p) => (p ? [p.slug] : [])), MORE_COUNT);
  return (
    <article className="wrap article-shell">
      <JsonLd
        data={[
          blogPosting({
            path,
            title: post.title,
            description: post.description,
            published: post.date,
            modified: post.updated ?? post.date,
            section: post.category,
            keywords: post.tags,
            words: wordCount(post),
            image: absoluteUrl(hasCover(post.slug) ? socialSrc(post.slug) : "/brand/snapfzz-api-512.png"),
          }),
          breadcrumbs([{ name: "Home", path: "/" }, { name: "Blog", path: "/blog" }, { name: post.title, path }]),
        ]}
      />
      <nav aria-label="Breadcrumb" className="crumbs">
        <Link href="/">Home</Link>
        <span aria-hidden="true">/</span>
        <Link href="/blog">Blog</Link>
        <span aria-hidden="true">/</span>
        <span aria-current="page">{post.category}</span>
      </nav>
      <header className="article-head">
        <p className="kicker-row">
          <span className="bkicker">{post.category}</span>
          <span className="faint meta">
            <time dateTime={post.date}>{postDate(post.date)}</time>
            {post.updated && <> · Updated <time dateTime={post.updated}>{postDate(post.updated)}</time></>} · {readingMinutes(post)} min read · Snapfzz team
          </span>
        </p>
        <h1 className="h1">{post.title}</h1>
        <p className="summary"><Inline text={post.summary} /></p>
      </header>
      <figure className="article-cover">
        <PostBanner slug={post.slug} title={post.title} category={post.category} />
      </figure>
      <div className="article-body">
        {toc.length > 2 && (
          <nav aria-label="On this page" className="toc">
            <strong>On this page</strong>
            <ol>{toc.map((h) => <li key={h.id}><a href={`#${h.id}`}>{h.text}</a></li>)}</ol>
          </nav>
        )}
        <div className="article-main">
          <div className="prose">
            {blocks.map((b, i) => <BlockView key={i} b={b} />)}
          </div>
          <section className="sources" aria-labelledby="sources">
            <h2 id="sources">Sources</h2>
            <ul>
              {post.sources.map((s) => (
                <li key={s.url}>{s.url.startsWith("/") ? <Link href={s.url}>{s.title}</Link> : <a href={s.url} rel="noopener">{s.title}</a>}</li>
              ))}
            </ul>
          </section>
        </div>
      </div>
      {(previous || next) && (
        <nav aria-label="More posts" className="pager">
          {previous ? (
            <Link href={`/blog/${previous.slug}`} rel="prev" className="pager-link">
              <span className="faint">← Previous post</span>
              <strong>{previous.title}</strong>
            </Link>
          ) : <span />}
          {next ? (
            <Link href={`/blog/${next.slug}`} rel="next" className="pager-link pager-next">
              <span className="faint">Next post →</span>
              <strong>{next.title}</strong>
            </Link>
          ) : <span />}
        </nav>
      )}
      {related.length > 0 && (
        <section className="related" aria-labelledby="related">
          <h2 id="related" className="bsec-title">Related posts</h2>
          <div className="bgrid bgrid-3">
            {related.map((r) => <PostCard key={r.slug} p={cardOf(r)} />)}
          </div>
        </section>
      )}
      {more.length > 0 && (
        <section className="related" aria-labelledby="more">
          <h2 id="more" className="bsec-title">More in {post.category}</h2>
          <Rail label={`More in ${post.category}`}>
            {more.map((r) => <PostCard key={r.slug} p={cardOf(r)} />)}
          </Rail>
        </section>
      )}
    </article>
  );
}
