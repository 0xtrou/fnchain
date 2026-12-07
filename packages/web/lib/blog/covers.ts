// Cover thumbnails live in public/blog/covers/<slug>.webp at 1200x800 (3:2). The list below is the
// set of files that exist; a test checks it against the posts and the folder.
export const COVER_WIDTH = 1200;
export const COVER_HEIGHT = 800;

export const COVER_SLUGS: readonly string[] = [
  "introducing-the-snapfzz-mcp-server",
  "changelog-december-2026",
  "connect-claude-code-codex-chatgpt-and-other-mcp-clients",
  "what-a-call-costs",
  "every-major-version-of-an-api-is-a-product",
  "finding-the-right-api-from-a-sentence",
  "errors-your-agent-can-act-on",
  "the-evm-networks-snapfzz-supports",
  "find-a-salt-for-a-uniswap-v4-hook-address",
  "liquidation-price-and-health-factor",
  "quote-a-swap-constant-product",
  "batch-calls-multicall3-and-safe-multisend",
  "verify-ethereum-signatures",
  "find-any-storage-slot",
  "rlp-explained",
  "abi-encode-calldata",
  "decode-an-evm-transaction",
  "how-we-test-every-api-with-golden-vectors",
  "why-every-api-returns-unsigned-transactions",
  "functional-apis-not-data-products",
];

const have = new Set(COVER_SLUGS);

export const hasCover = (slug: string): boolean => have.has(slug);
export const coverSrc = (slug: string): string => `/blog/covers/${slug}.webp`;

export type CoverChain = "ethereum" | "base" | "optimism" | "arbitrum" | "polygon" | "bnb";

/**
 * Chain marks shown on a cover, as files in public/brand/chains. Only posts whose subject is a chain have any:
 * the EVM APIs get Ethereum, the networks post gets the main networks it lists. MCP, billing, versions and errors posts get none.
 */
export const COVER_CHAINS: Readonly<Record<string, readonly CoverChain[]>> = {
  "changelog-december-2026": ["ethereum"],
  "the-evm-networks-snapfzz-supports": ["ethereum", "base", "arbitrum", "optimism", "polygon", "bnb"],
  "find-a-salt-for-a-uniswap-v4-hook-address": ["ethereum"],
  "liquidation-price-and-health-factor": ["ethereum"],
  "quote-a-swap-constant-product": ["ethereum"],
  "batch-calls-multicall3-and-safe-multisend": ["ethereum"],
  "verify-ethereum-signatures": ["ethereum"],
  "find-any-storage-slot": ["ethereum"],
  "rlp-explained": ["ethereum"],
  "abi-encode-calldata": ["ethereum"],
  "decode-an-evm-transaction": ["ethereum"],
};
