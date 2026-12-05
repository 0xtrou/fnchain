import type { Metadata } from "next";
import Link from "next/link";
import { posts, postDate } from "@/lib/blog";

export const metadata: Metadata = { title: "Blog", description: "Product news, engineering notes and the changelog." };

export default function BlogIndex() {
  const [first, ...rest] = posts;
  return (
    <section className="wrap blog-wrap">
      <div className="sec-head" style={{ alignItems: "flex-end" }}>
        <div style={{ gap: 10 }}>
          <h1 className="h1" style={{ fontSize: 48, lineHeight: "54px" }}>Blog</h1>
          <p className="lead">Product news, engineering notes and the changelog.</p>
        </div>
      </div>
      {first && (
        <Link href={`/blog/${first.slug}`} className="card blog-feature">
          <div className="stack" style={{ gap: 12 }}>
            <span className="faint" style={{ fontSize: 13 }}>{first.category} · {postDate(first.date)}</span>
            <h2 className="h2" style={{ fontSize: 30, lineHeight: "38px" }}>{first.title}</h2>
            <p className="muted">{first.summary}</p>
          </div>
          <pre className="code">{`> search_apis "verify ethereum signature"\n  evm.sig.verify   1 credit\n\n> call_api evm.sig.verify\n  Valid. Signer 0x71C7…976F`}</pre>
        </Link>
      )}
      <div>
        {rest.map((p) => (
          <Link key={p.slug} href={`/blog/${p.slug}`} className="post">
            <span className="faint" style={{ fontSize: 13 }}>{postDate(p.date)}<br />{p.category}</span>
            <div className="stack" style={{ gap: 6 }}>
              <h3 className="h3">{p.title}</h3>
              <p className="muted" style={{ fontSize: 14 }}>{p.summary}</p>
            </div>
          </Link>
        ))}
      </div>
    </section>
  );
}
