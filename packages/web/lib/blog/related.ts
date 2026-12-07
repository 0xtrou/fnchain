// Pure ranking helpers for the blog. They take the post list as an argument so tests can pass fixtures.
import type { Post } from "./types";

/** Newest first, as `posts` is sorted. */
type Pool = readonly Post[];

const newestFirst = (a: Post, b: Post): number => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0);

/** Tags that name an API id (`evm.tx.decode`) say little about the topic, so they do not count as shared tags. */
const topicTags = (p: Post): string[] => p.tags.filter((t) => !t.includes("."));

export function sharedTagCount(a: Post, b: Post): number {
  const mine = new Set(topicTags(a).map((t) => t.toLowerCase()));
  return topicTags(b).filter((t) => mine.has(t.toLowerCase())).length;
}

/**
 * Up to `limit` posts to read next, never the post itself and never twice.
 * Order: the post's own `related` list, then the same category, then shared tags (most shared first), then the latest.
 * Inside each step, newer posts come first and ties keep the order of `pool`.
 */
export function rankRelated(post: Post, pool: Pool, limit = 6): Post[] {
  const others = pool.filter((p) => p.slug !== post.slug);
  const bySlug = new Map(others.map((p) => [p.slug, p]));
  const out: Post[] = [];
  const seen = new Set<string>();
  const add = (list: readonly Post[]): void => {
    for (const p of list) {
      if (out.length >= limit) return;
      if (seen.has(p.slug)) continue;
      seen.add(p.slug);
      out.push(p);
    }
  };
  add(post.related.map((s) => bySlug.get(s)).filter((p): p is Post => Boolean(p)));
  add([...others].filter((p) => p.category === post.category).sort(newestFirst));
  add([...others].filter((p) => sharedTagCount(post, p) > 0).sort((a, b) => sharedTagCount(post, b) - sharedTagCount(post, a) || newestFirst(a, b)));
  add([...others].sort(newestFirst));
  return out;
}

/** The post published just before this one (`previous`) and just after it (`next`), by date then list order. */
export function adjacentPosts(post: Post, pool: Pool): { previous?: Post; next?: Post } {
  const i = pool.findIndex((p) => p.slug === post.slug);
  if (i < 0) return {};
  return { next: i > 0 ? pool[i - 1] : undefined, previous: i < pool.length - 1 ? pool[i + 1] : undefined };
}

/** Posts of one category, newest first, without the posts listed in `skip`. */
export function moreInCategory(post: Post, pool: Pool, skip: readonly string[] = [], limit = 8): Post[] {
  const hide = new Set([post.slug, ...skip]);
  return pool.filter((p) => p.category === post.category && !hide.has(p.slug)).sort(newestFirst).slice(0, limit);
}

export type TagCount = { tag: string; count: number };

/** Topic tags used by at least `min` posts, most used first, then alphabetical. */
export function popularTags(pool: Pool, min = 2, limit = 12): TagCount[] {
  const counts = new Map<string, number>();
  for (const p of pool) for (const t of new Set(topicTags(p))) counts.set(t, (counts.get(t) ?? 0) + 1);
  return [...counts]
    .filter(([, n]) => n >= min)
    .map(([tag, count]) => ({ tag, count }))
    .sort((a, b) => b.count - a.count || a.tag.localeCompare(b.tag))
    .slice(0, limit);
}

export type CategoryCount<C extends string = string> = { category: C; count: number };

/** Categories that have posts, in the order given by `order`. */
export function categoryCounts<C extends string>(pool: Pool, order: readonly C[]): CategoryCount<C>[] {
  return order.map((category) => ({ category, count: pool.filter((p) => p.category === category).length })).filter((c) => c.count > 0);
}
