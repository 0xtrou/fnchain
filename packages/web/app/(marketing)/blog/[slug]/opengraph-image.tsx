import { postBySlug, postDate, posts } from "@/lib/blog";
import { renderOg } from "@/lib/og";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz blog post";
export const dynamicParams = false;

export function generateStaticParams() {
  return posts.map((p) => ({ slug: p.slug }));
}

export default async function Image({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  const p = postBySlug(slug);
  return renderOg({ eyebrow: p?.category ?? "Blog", title: p?.title ?? "Snapfzz blog", subtitle: p?.description, meta: p ? postDate(p.date) : "snapfzz.com/blog" });
}
