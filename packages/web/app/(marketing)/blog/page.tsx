import { JsonLd } from "@/components/JsonLd";
import { BlogBrowser } from "@/components/blog/BlogBrowser";
import { BlogCarousel } from "@/components/blog/BlogCarousel";
import { PostCard } from "@/components/blog/PostCard";
import { Rail } from "@/components/blog/Rail";
import { posts } from "@/lib/blog";
import { CATEGORY_ORDER, cardOf } from "@/lib/blog/card";
import { categoryCounts, popularTags } from "@/lib/blog/related";
import { blogIndex, breadcrumbs } from "@/lib/seo/jsonld";
import { pageMetadata } from "@/lib/seo/metadata";

const DESCRIPTION = "Product news, engineering notes and guides to the Snapfzz blockchain APIs, with examples taken from tested vectors.";
const FEATURED = 5;
const RAIL_MIN = 3;

export const metadata = pageMetadata({ title: "Blog", description: DESCRIPTION, path: "/blog" });

export default function BlogIndex() {
  const cards = posts.map(cardOf);
  const categories = categoryCounts(posts, CATEGORY_ORDER);
  const rails = categories.filter((c) => c.count >= RAIL_MIN);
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
        <p className="lead">Product news, engineering notes and guides. Every example comes from a tested vector.</p>
      </header>
      <BlogCarousel posts={cards.slice(0, FEATURED)} />
      <BlogBrowser posts={cards} categories={categories} tags={popularTags(posts)} />
      {rails.map(({ category }) => {
        const list = cards.filter((c) => c.category === category);
        return (
          <section key={category} className="brail" aria-labelledby={`rail-${category}`}>
            <div className="bsec-head">
              <h2 className="bsec-title" id={`rail-${category}`}>{category}</h2>
              <p className="faint">{list.length} posts</p>
            </div>
            <Rail label={`${category} posts`}>
              {list.map((p) => <PostCard key={p.slug} p={p} />)}
            </Rail>
          </section>
        );
      })}
    </section>
  );
}
