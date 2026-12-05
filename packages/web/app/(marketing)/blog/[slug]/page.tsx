import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { posts, postDate } from "@/lib/blog";

type Params = { slug: string };
export function generateStaticParams(): Params[] {
  return posts.map((p) => ({ slug: p.slug }));
}
export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { slug } = await params;
  const p = posts.find((x) => x.slug === slug);
  return { title: p?.title ?? "Blog", description: p?.summary };
}

export default async function PostPage({ params }: { params: Promise<Params> }) {
  const { slug } = await params;
  const post = posts.find((p) => p.slug === slug);
  if (!post) notFound();
  return (
    <article className="wrap" style={{ maxWidth: 720, paddingTop: 56, paddingBottom: 96, display: "flex", flexDirection: "column", gap: 20 }}>
      <Link href="/blog" className="faint" style={{ fontSize: 13 }}>‹ Blog</Link>
      <span className="faint" style={{ fontSize: 13 }}>{post.category} · {postDate(post.date)}</span>
      <h1 className="h1" style={{ fontSize: 40, lineHeight: "48px" }}>{post.title}</h1>
      <p className="lead">{post.summary}</p>
      {post.body.map((t) => (
        <p key={t} style={{ fontSize: 16, lineHeight: "28px" }}>{t}</p>
      ))}
    </article>
  );
}
