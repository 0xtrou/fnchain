// Cover images live in public/blog/covers, built by scripts/build-blog-covers.ts:
//   <slug>.webp         1200x800  thumbnail: cards, carousel, rails, related posts
//   <slug>-banner.webp  1600x640  hero banner at the top of the post page
//   <slug>-social.jpg   1200x630  Open Graph and Twitter image
// The words on the images come from COVER_COPY below, not from the image model.
export const COVER_WIDTH = 1200;
export const COVER_HEIGHT = 800;
export const BANNER_WIDTH = 1600;
export const BANNER_HEIGHT = 640;
export const SOCIAL_WIDTH = 1200;
export const SOCIAL_HEIGHT = 630;

export type CoverChain = "ethereum" | "optimism" | "arbitrum" | "polygon" | "bnb";

export type CoverCopy = {
  /** The post category in capitals. */
  eyebrow: "PRODUCT" | "GUIDES" | "ENGINEERING" | "CHANGELOG";
  /** Two to six words. */
  headline: string;
  /** At most eight words. */
  subline: string;
  /**
   * Official chain marks in public/brand/chains. Only posts whose subject is a chain have any: the EVM APIs get
   * Ethereum, the networks post gets the main networks it lists. MCP, billing, versions and errors posts get none.
   */
  chains: readonly CoverChain[];
};

const none: readonly CoverChain[] = [];
const eth: readonly CoverChain[] = ["ethereum"];

export const COVER_COPY: Readonly<Record<string, CoverCopy>> = {
  "introducing-the-fnchain-mcp-server": { eyebrow: "PRODUCT", headline: "Give your agent four tools", subline: "Discover APIs, read schemas, call them.", chains: none },
  "changelog-december-2026": { eyebrow: "CHANGELOG", headline: "The first Fnchain release", subline: "Nine EVM APIs, an MCP server, credits.", chains: eth },
  "connect-claude-code-codex-chatgpt-and-other-mcp-clients": { eyebrow: "GUIDES", headline: "Connect any MCP client", subline: "One URL. Sign in once.", chains: none },
  "what-a-call-costs": { eyebrow: "PRODUCT", headline: "Pay only for calls that work", subline: "Credits by tier. Failed calls are free.", chains: none },
  "every-major-version-of-an-api-is-a-product": { eyebrow: "ENGINEERING", headline: "Pin the API version you use", subline: "Each major version has its own tier.", chains: none },
  "finding-the-right-api-from-a-sentence": { eyebrow: "ENGINEERING", headline: "Find an API in plain words", subline: "Simple keyword ranking. No model call.", chains: none },
  "errors-your-agent-can-act-on": { eyebrow: "ENGINEERING", headline: "Errors your agent can act on", subline: "Stable codes, retry hints, docs links.", chains: none },
  "the-evm-networks-fnchain-supports": { eyebrow: "GUIDES", headline: "One API, 15 EVM networks", subline: "12 mainnets and 3 test networks.", chains: ["ethereum", "arbitrum", "optimism", "polygon", "bnb"] },
  "find-a-salt-for-a-uniswap-v4-hook-address": { eyebrow: "GUIDES", headline: "Mine a Uniswap v4 hook address", subline: "Find the CREATE2 salt.", chains: eth },
  "liquidation-price-and-health-factor": { eyebrow: "GUIDES", headline: "Know your liquidation price", subline: "Collateral price where health factor hits 1.", chains: eth },
  "quote-a-swap-constant-product": { eyebrow: "GUIDES", headline: "Quote a swap before sending", subline: "Fee, price impact and reserves after.", chains: eth },
  "batch-calls-multicall3-and-safe-multisend": { eyebrow: "GUIDES", headline: "Batch up to 256 calls", subline: "Multicall3 or Safe MultiSend calldata.", chains: eth },
  "verify-ethereum-signatures": { eyebrow: "GUIDES", headline: "Verify any Ethereum signature", subline: "EIP-191, EIP-712 and EIP-1271.", chains: eth },
  "find-any-storage-slot": { eyebrow: "GUIDES", headline: "Find any Solidity storage slot", subline: "Mappings, arrays and structs.", chains: eth },
  "rlp-explained": { eyebrow: "GUIDES", headline: "Encode and decode RLP", subline: "Rejects malformed RLP input.", chains: eth },
  "abi-encode-calldata": { eyebrow: "GUIDES", headline: "ABI-encode calldata from JSON", subline: "Selector and signature included.", chains: eth },
  "decode-an-evm-transaction": { eyebrow: "GUIDES", headline: "Decode any EVM transaction", subline: "Five types. Sender recovered.", chains: eth },
  "how-we-test-every-api-with-golden-vectors": { eyebrow: "ENGINEERING", headline: "Every API ships with golden vectors", subline: "Exact outputs, with sources noted.", chains: none },
  "why-every-api-returns-unsigned-transactions": { eyebrow: "ENGINEERING", headline: "We never touch your keys", subline: "Every API returns unsigned transactions.", chains: none },
  "functional-apis-not-data-products": { eyebrow: "PRODUCT", headline: "APIs that are just functions", subline: "Input in, output out. No risk scores.", chains: none },
};

export const COVER_SLUGS: readonly string[] = Object.keys(COVER_COPY);

export const hasCover = (slug: string): boolean => slug in COVER_COPY;
export const coverSrc = (slug: string): string => `/blog/covers/${slug}.webp`;
export const bannerSrc = (slug: string): string => `/blog/covers/${slug}-banner.webp`;
export const socialSrc = (slug: string): string => `/blog/covers/${slug}-social.jpg`;

/** Alt text for a cover: the headline and the subline. */
export const coverAlt = (slug: string, fallback: string): string => {
  const c = COVER_COPY[slug];
  return c ? `${c.headline}. ${c.subline}` : fallback;
};
