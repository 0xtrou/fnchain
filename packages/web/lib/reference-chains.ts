// The chains with their own API reference page (/docs/api/<chain>). The pages, the sitemap and the share images
// read this list, so a chain with a page always has a card.
import { catalogStats } from "./catalog-stats";
import { catalog } from "./config";

/** Chains with their own reference page; "multi" holds the chain-agnostic APIs. */
export const REFERENCE_CHAINS = ["evm", "solana", "ton", "sui", "bitcoin", "multi"] as const;

export function isReferenceChain(id: string): boolean {
  return (REFERENCE_CHAINS as readonly string[]).includes(id);
}

/** Live and planned counts of one chain. */
export function chainCounts(chain: string) {
  const live = new Set(catalogStats().liveIds);
  const list = catalog.filter((a) => a.chain === chain);
  const liveCount = list.filter((a) => live.has(a.id)).length;
  return { list, live, liveCount, planned: list.length - liveCount };
}

/** Reference chains with at least one API, so with a page. */
export const pagedChains = (): string[] => REFERENCE_CHAINS.filter((c) => chainCounts(c).list.length > 0);
