import Link from "next/link";
import { JsonLd } from "@/components/JsonLd";
import { posts, postDate, readingMinutes } from "@/lib/blog";
import { blogIndex, breadcrumbs } from "@/lib/seo/jsonld";
import { pageMetadata } from "@/lib/seo/metadata";

const DESCRIPTION = "Product news, engineering notes and guides to the Snapfzz blockchain APIs, with examples taken from tested vectors.";

export const metadata = pageMetadata({ title: "Blog", description: DESCRIPTION, path: "/blog" });

export default function BlogIndex() {
  const [first, ...rest] = posts;
  return (
    <section className="wrap blog-wrap">
      <JsonLd
        data={[
          blogIndex(posts.map((p) => ({ path: `/blog/${p.slug}`, title: p.title, description: p.description, published: p.date }))),
          breadcrumbs([{ name: "Home", path: "/" }, { name: "Blog", path: "/blog" }]),
        ]}
      />
      <div className="sec-head" style={{ alignItems: "flex-end" }}>
        <div style={{ gap: 10 }}>
          <h1 className="h1" style={{ fontSize: 48, lineHeight: "54px" }}>Blog</h1>
          <p className="lead">Product news, engineering notes and guides. Every example comes from a tested vector.</p>
        </div>
      </div>
      {first && (
        <Link href={`/blog/${first.slug}`} className="card blog-feature">
          <div className="stack" style={{ gap: 12 }}>
            <span className="faint" style={{ fontSize: 13 }}>{first.category} · {postDate(first.date)} · {readingMinutes(first)} min read</span>
            <h2 className="h2" style={{ fontSize: 30, lineHeight: "38px" }}>{first.title}</h2>
            <p className="muted">{first.summary}</p>
          </div>
        </Link>
      )}
      <div>
        {rest.map((p) => (
          <Link key={p.slug} href={`/blog/${p.slug}`} className="post">
            <span className="faint" style={{ fontSize: 13 }}>{postDate(p.date)}<br />{p.category}</span>
            <div className="stack" style={{ gap: 6 }}>
              <h2 className="h3">{p.title}</h2>
              <p className="muted" style={{ fontSize: 14 }}>{p.summary}</p>
            </div>
          </Link>
        ))}
      </div>
    </section>
  );
}
