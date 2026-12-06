import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { Inline } from "@/components/Inline";
import { JsonLd } from "@/components/JsonLd";
import { blocksOf, postBySlug, postDate, posts, readingMinutes, relatedPosts, wordCount } from "@/lib/blog";
import type { Block } from "@/lib/blog";
import { absoluteUrl, pageMetadata } from "@/lib/seo/metadata";
import { blogPosting, breadcrumbs } from "@/lib/seo/jsonld";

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
  const related = relatedPosts(post);
  return (
    <article className="wrap article">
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
            image: absoluteUrl("/brand/snapfzz-api-512.png"),
          }),
          breadcrumbs([{ name: "Home", path: "/" }, { name: "Blog", path: "/blog" }, { name: post.title, path }]),
        ]}
      />
      <nav aria-label="Breadcrumb" className="crumbs">
        <Link href="/blog">Blog</Link>
      </nav>
      <header className="article-head">
        <p className="faint meta">
          {post.category} · <time dateTime={post.date}>{postDate(post.date)}</time>
          {post.updated && <> · Updated <time dateTime={post.updated}>{postDate(post.updated)}</time></>} · {readingMinutes(post)} min read · Snapfzz team
        </p>
        <h1 className="h1">{post.title}</h1>
        <p className="summary"><Inline text={post.summary} /></p>
      </header>
      {toc.length > 2 && (
        <nav aria-label="On this page" className="toc">
          <strong>On this page</strong>
          <ol>{toc.map((h) => <li key={h.id}><a href={`#${h.id}`}>{h.text}</a></li>)}</ol>
        </nav>
      )}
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
      {related.length > 0 && (
        <section className="related" aria-labelledby="related">
          <h2 id="related">Related posts</h2>
          <div className="related-grid">
            {related.map((r) => (
              <Link key={r.slug} href={`/blog/${r.slug}`} className="card">
                <span className="faint">{r.category} · {postDate(r.date)}</span>
                <strong>{r.title}</strong>
              </Link>
            ))}
          </div>
        </section>
      )}
    </article>
  );
}
