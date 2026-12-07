import { plain } from "./build";
import { postDate, readingMinutes } from "./index";
import type { Post, PostCategory } from "./types";

/** What a post card needs. Plain data, so it can cross from a Server Component to a Client Component. */
export type CardPost = {
  slug: string;
  title: string;
  summary: string;
  category: PostCategory;
  date: string;
  dateLabel: string;
  minutes: number;
  tags: string[];
};

export const CATEGORY_ORDER: readonly PostCategory[] = ["Product", "Guides", "Engineering", "Changelog"];

export const cardOf = (p: Post): CardPost => ({
  slug: p.slug,
  title: p.title,
  summary: plain(p.summary),
  category: p.category,
  date: p.date,
  dateLabel: postDate(p.date),
  minutes: readingMinutes(p),
  tags: p.tags.filter((t) => !t.includes(".")),
});
