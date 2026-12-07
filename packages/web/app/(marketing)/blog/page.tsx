import { JsonLd } from "@/components/JsonLd";
import { BlogBrowser } from "@/components/blog/BlogBrowser";
import { BlogCarousel } from "@/components/blog/BlogCarousel";
import { posts } from "@/lib/blog";
import { CATEGORY_ORDER, cardOf } from "@/lib/blog/card";
import { categoryCounts, popularTags } from "@/lib/blog/related";
import { blogIndex, breadcrumbs } from "@/lib/seo/jsonld";
import { metaFor, seoPage } from "@/lib/seo/pages";

const FEATURED = 5;

export const metadata = metaFor("/blog");

export default function BlogIndex() {
  const cards = posts.map(cardOf);
  const categories = categoryCounts(posts, CATEGORY_ORDER);
  return (
    <section className="wrap blog-wrap">
      <JsonLd
        data={[
          blogIndex(posts.map((p) => ({ path: `/blog/${p.slug}`, title: p.title, description: p.description, published: p.date }))),
          breadcrumbs([{ name: "Home", path: "/" }, { name: "Blog", path: "/blog" }]),
        ]}
      />
      <header className="blog-head">
        <h1 className="h1">Blog</h1>
        <p className="lead">{seoPage("/blog").summary}</p>
      </header>
      <BlogCarousel posts={cards.slice(0, FEATURED)} />
      <BlogBrowser posts={cards} categories={categories} tags={popularTags(posts)} />
    </section>
  );
}
