import { describe, expect, test } from "bun:test";
import { adjacentPosts, categoryCounts, moreInCategory, popularTags, rankRelated, sharedTagCount } from "../lib/blog/related";
import { posts } from "../lib/blog";
import type { Post, PostCategory } from "../lib/blog/types";

const mk = (slug: string, date: string, category: PostCategory, tags: string[] = [], related: string[] = []): Post => ({
  slug, title: slug, description: slug, summary: slug, date, category, tags, related, sources: [], body: [],
});

// Newest first, like the real list.
const pool: Post[] = [
  mk("a", "2026-12-05", "Guides", ["abi", "calldata"], ["f"]),
  mk("b", "2026-12-04", "Product", ["mcp", "agents"]),
  mk("c", "2026-12-03", "Guides", ["rlp"]),
  mk("d", "2026-12-02", "Engineering", ["mcp", "agents", "launch"]),
  mk("e", "2026-12-01", "Guides", ["calldata"]),
  mk("f", "2026-11-30", "Changelog", ["x.y.z"]),
  mk("g", "2026-11-29", "Product", ["mcp"]),
  mk("h", "2026-11-28", "Engineering", []),
];

describe("rankRelated", () => {
  test("related first, then category, then shared tags, then latest", () => {
    const got = rankRelated(pool[0]!, pool, 6).map((p) => p.slug);
    expect(got).toEqual(["f", "c", "e", "b", "d", "g"]);
  });
  test("never includes the post itself or repeats a post", () => {
    for (const p of pool) {
      const got = rankRelated(p, pool, 6).map((r) => r.slug);
      expect(got).not.toContain(p.slug);
      expect(new Set(got).size).toBe(got.length);
      expect(got.length).toBe(6);
    }
  });
  test("ignores related slugs that do not exist and respects the limit", () => {
    const p = mk("z", "2026-12-06", "Product", [], ["missing", "h"]);
    expect(rankRelated(p, [p, ...pool], 3).map((r) => r.slug)).toEqual(["h", "b", "g"]);
  });
  test("tags that are API ids do not count as shared", () => {
    expect(sharedTagCount(mk("p", "2026-01-01", "Guides", ["evm.tx.decode", "abi"]), mk("q", "2026-01-01", "Guides", ["evm.tx.decode"]))).toBe(0);
    expect(sharedTagCount(pool[1]!, pool[3]!)).toBe(2);
  });
  test("returns fewer posts when the pool is small", () => {
    expect(rankRelated(pool[0]!, [pool[0]!, pool[1]!], 6).map((r) => r.slug)).toEqual(["b"]);
    expect(rankRelated(pool[0]!, [pool[0]!], 6)).toEqual([]);
  });
  test("real posts: six related posts for every post", () => {
    for (const p of posts) {
      const got = rankRelated(p, posts);
      expect(got.length).toBe(6);
      const own = p.related.slice(0, 6);
      expect(got.slice(0, own.length).map((r) => r.slug)).toEqual(own);
    }
  });
});

describe("adjacentPosts", () => {
  test("previous is older, next is newer", () => {
    expect(adjacentPosts(pool[2]!, pool)).toEqual({ next: pool[1], previous: pool[3] });
  });
  test("the ends have one neighbour", () => {
    expect(adjacentPosts(pool[0]!, pool)).toEqual({ next: undefined, previous: pool[1] });
    expect(adjacentPosts(pool[7]!, pool)).toEqual({ next: pool[6], previous: undefined });
  });
  test("an unknown post has none", () => {
    expect(adjacentPosts(mk("zz", "2026-01-01", "Guides"), pool)).toEqual({});
  });
});

describe("moreInCategory, popularTags, categoryCounts", () => {
  test("same category, newest first, skipping listed slugs", () => {
    expect(moreInCategory(pool[0]!, pool).map((p) => p.slug)).toEqual(["c", "e"]);
    expect(moreInCategory(pool[0]!, pool, ["c"]).map((p) => p.slug)).toEqual(["e"]);
  });
  test("popular tags need two posts and skip API ids", () => {
    expect(popularTags(pool)).toEqual([{ tag: "mcp", count: 3 }, { tag: "agents", count: 2 }, { tag: "calldata", count: 2 }]);
    expect(popularTags(pool, 1, 2).length).toBe(2);
  });
  test("category counts follow the given order and drop empty categories", () => {
    const order: PostCategory[] = ["Product", "Guides", "Engineering", "Changelog"];
    expect(categoryCounts(pool, order)).toEqual([{ category: "Product", count: 2 }, { category: "Guides", count: 3 }, { category: "Engineering", count: 2 }, { category: "Changelog", count: 1 }]);
    expect(categoryCounts([pool[0]!], order)).toEqual([{ category: "Guides", count: 1 }]);
  });
});
