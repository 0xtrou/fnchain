import { blockWords } from "./build";
import type { Block, Post } from "./types";
import { post as introducing } from "./posts/introducing-the-snapfzz-mcp-server";
import { post as unsigned } from "./posts/why-every-api-returns-unsigned-transactions";
import { post as search } from "./posts/finding-the-right-api-from-a-sentence";
import { post as errors } from "./posts/errors-your-agent-can-act-on";
import { post as vectorsPost } from "./posts/how-we-test-every-api-with-golden-vectors";
import { post as functional } from "./posts/functional-apis-not-data-products";
import { post as connect } from "./posts/connect-claude-code-codex-chatgpt-and-other-mcp-clients";
import { post as versions } from "./posts/every-major-version-of-an-api-is-a-product";
import { post as changelog } from "./posts/changelog-december-2026";
import { post as decode } from "./posts/decode-an-evm-transaction";
import { post as encode } from "./posts/abi-encode-calldata";
import { post as rlp } from "./posts/rlp-explained";
import { post as sigs } from "./posts/verify-ethereum-signatures";
import { post as storage } from "./posts/find-any-storage-slot";
import { post as batch } from "./posts/batch-calls-multicall3-and-safe-multisend";
import { post as quote } from "./posts/quote-a-swap-constant-product";
import { post as liquidation } from "./posts/liquidation-price-and-health-factor";
import { post as hook } from "./posts/find-a-salt-for-a-uniswap-v4-hook-address";
import { post as networks } from "./posts/the-evm-networks-snapfzz-supports";
import { post as cost } from "./posts/what-a-call-costs";

export type { Block, Post } from "./types";

const all: Post[] = [
  introducing, unsigned, search, errors, vectorsPost, functional, connect, versions, changelog,
  decode, encode, rlp, sigs, storage, batch, quote, liquidation, hook, networks, cost,
];

/** Newest first. Same-day posts keep the order of the list above. */
export const posts: Post[] = [...all].sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : all.indexOf(a) - all.indexOf(b)));

export const postBySlug = (slug: string): Post | undefined => posts.find((p) => p.slug === slug);

export const blocksOf = (post: Post): Block[] => (typeof post.body === "function" ? post.body() : post.body);

export const wordCount = (post: Post): number => blocksOf(post).reduce((n, b) => n + blockWords(b), 0);

/** Reading time at 200 words a minute, at least one minute. */
export const readingMinutes = (post: Post): number => Math.max(1, Math.round(wordCount(post) / 200));

export const relatedPosts = (post: Post): Post[] => post.related.map(postBySlug).filter((p): p is Post => Boolean(p));

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
export function postDate(iso: string): string {
  const d = new Date(`${iso}T00:00:00Z`);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}
